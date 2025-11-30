#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use serde_json::json;

use aws_config::meta::region::RegionProviderChain;
use aws_sdk_s3::config::Region;
use aws_sdk_s3::primitives::ByteStream;    // ✅ CORRECT import
use aws_sdk_s3::Client;

use chrono::{DateTime, Utc};
use chrono::TimeZone;
use std::path::PathBuf;

/// ------------------------------------------------------------
/// AWS CLIENT INITIALIZER
/// ------------------------------------------------------------
async fn get_s3_client() -> Result<Client, String> {
    let region_provider = RegionProviderChain::default_provider().or_else("us-east-1");
    let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region(region_provider)
        .load()
        .await;

    Ok(Client::new(&config))
}

/// ------------------------------------------------------------
/// LIST BUCKETS
/// ------------------------------------------------------------
#[tauri::command]
async fn list_buckets() -> Result<Vec<String>, String> {
    let client = get_s3_client().await?;

    let out = client
        .list_buckets()
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let buckets = out
        .buckets
        .unwrap_or_default()
        .into_iter()
        .filter_map(|b| b.name)
        .collect();

    Ok(buckets)
}

/// ------------------------------------------------------------
/// CREATE BUCKET (simple version)
/// ------------------------------------------------------------

#[tauri::command]
async fn create_bucket(name: String) -> Result<(), String> {
    use aws_sdk_s3::types::{BucketLocationConstraint, CreateBucketConfiguration};
    use aws_sdk_s3::operation::create_bucket::CreateBucketError;
    use aws_sdk_s3::error::ProvideErrorMetadata;

    let region_provider = RegionProviderChain::default_provider().or_else("us-east-1");
    let region = region_provider.region().await.unwrap();
    let region_str = region.as_ref();

    let cfg = aws_config::from_env().region(region.clone()).load().await;
    let client = Client::new(&cfg);

    let result = if region_str == "us-east-1" {
        client
            .create_bucket()
            .bucket(&name)
            .send()
            .await
    } else {
        client
            .create_bucket()
            .bucket(&name)
            .create_bucket_configuration(
                CreateBucketConfiguration::builder()
                    .location_constraint(BucketLocationConstraint::from(region_str))
                    .build()
            )
            .send()
            .await
    };

    match result {
        Ok(_) => Ok(()),

        Err(e) => {
            // Try extracting AWS error metadata
            if let Some(service_err) = e.as_service_error() {
                let code = service_err.code().unwrap_or("UnknownError");
                let msg  = service_err.message().unwrap_or("Unknown AWS error");

                return Err(format!("{}: {}", code, msg));
            }

            // Fallback for non-AWS errors
            Err(format!("Unknown error: {}", e))
        }
    }
}

// #[tauri::command]
// async fn create_bucket(name: String) -> Result<(), String> {
//     let region_provider = RegionProviderChain::default_provider().or_else("us-east-1");
//     let region = region_provider.region().await.unwrap();
//     let region_str = region.as_ref();

//     let config = aws_config::from_env().region(region.clone()).load().await;
//     let client = Client::new(&config);

//     println!("➡ Creating bucket '{}' in region '{}'", name, region_str);

//     let result = if region_str == "us-east-1" {
//         client.create_bucket()
//             .bucket(&name)
//             .send()
//             .await
//     } else {
//         client.create_bucket()
//             .bucket(&name)
//             .create_bucket_configuration(
//                 aws_sdk_s3::types::CreateBucketConfiguration::builder()
//                     .location_constraint(
//                         aws_sdk_s3::types::BucketLocationConstraint::from(region_str)
//                     )
//                     .build()
//             )
//             .send()
//             .await
//     };

//     match result {
//         Ok(_) => Ok(()),
//         Err(e) => {
//             eprintln!("❌ AWS ERROR (debug): {:#?}", e);

//             Err(format!(
//                 "AWS failed: {}",
//                 e.to_string()
//             ))
//         }
//     }
// }

/// ------------------------------------------------------------
/// DELETE BUCKET
/// ------------------------------------------------------------
// #[tauri::command]
// async fn delete_bucket(name: String) -> Result<(), String> {
//     let client = get_s3_client().await?;

//     client
//         .delete_bucket()
//         .bucket(&name)
//         .send()
//         .await
//         .map_err(|e| e.to_string())?;

//     Ok(())
// }
#[tauri::command]
async fn delete_bucket(name: String) -> Result<String, String> {
    let client = get_s3_client().await?;

    match client.delete_bucket().bucket(&name).send().await {
        Ok(_) => Ok(format!("Bucket {} deleted", name)),
        Err(e) => Err(format!("AWS error deleting bucket {}: {}", name, e))
    }
}

/// ------------------------------------------------------------
/// BUCKET DETAILS (region + creation date)
/// ------------------------------------------------------------
#[tauri::command]
async fn get_bucket_details(name: String) -> Result<serde_json::Value, String> {
    // bring chrono TimeZone into scope earlier: use chrono::{DateTime, Utc, TimeZone};
    let region_provider = RegionProviderChain::default_provider().or_else("us-east-1");
    let region = region_provider.region().await.unwrap_or_else(|| Region::new("us-east-1"));

    let config = aws_config::from_env().region(region.clone()).load().await;
    let client = Client::new(&config);

    // 1) bucket region
    let location_resp = client
        .get_bucket_location()
        .bucket(&name)
        .send()
        .await
        .map_err(|e| format!("Failed to get bucket location: {}", e))?;

    let region_name = location_resp
        .location_constraint
        .as_ref()
        .map(|r| r.as_str().to_string())
        .unwrap_or_else(|| "us-east-1".to_string());

    // 2) creation date via list_buckets
    let buckets_resp = client
        .list_buckets()
        .send()
        .await
        .map_err(|e| format!("Failed to list buckets: {}", e))?;

    let bucket_info = buckets_resp
        .buckets
        .unwrap_or_default()
        .into_iter()
        .find(|b| b.name.as_deref() == Some(&name));

    let creation_date: Option<String> = bucket_info.and_then(|b| {
        b.creation_date.map(|d| {
            let secs = d.secs();
            let nanos = d.subsec_nanos() as u32;

            // Works on older Chrono versions
            let dt = Utc.timestamp(secs, nanos);
            dt.to_rfc3339()
        })
    });

    let json = serde_json::json!({
        "name": name,
        "region": region_name,
        "creation_date": creation_date.unwrap_or_else(|| "unknown".into())
    });

    Ok(json)
}


/// ------------------------------------------------------------
/// LIST OBJECTS IN BUCKET
/// ------------------------------------------------------------
#[derive(Serialize)]
struct ObjectItem {
    key: String,
    size: i64,
}

#[tauri::command]
async fn list_objects(bucket: String) -> Result<Vec<ObjectItem>, String> {
    let client = get_s3_client().await?;

    let out = client
        .list_objects_v2()
        .bucket(&bucket)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let mut objs = vec![];

    if let Some(contents) = out.contents {
        for o in contents {
            objs.push(ObjectItem {
                key: o.key.unwrap_or_default(),
                size: o.size.unwrap_or(0),
            });
        }
    }

    Ok(objs)
}

/// ------------------------------------------------------------
/// UPLOAD SINGLE FILE
/// ------------------------------------------------------------
#[derive(Debug, Deserialize)]
pub struct UploadPayload {
    pub bucket: String,
    pub key: String,
    #[serde(rename = "localPath")]
    pub local_path: String,
}

#[tauri::command]
async fn upload_file(payload: UploadPayload) -> Result<String, String> {
    use aws_sdk_s3::primitives::ByteStream;

    let client = get_s3_client().await?;

    let body = ByteStream::from_path(&payload.local_path)
        .await
        .map_err(|e| format!("File read error: {}", e))?;

    client
        .put_object()
        .bucket(&payload.bucket)
        .key(&payload.key)
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Upload error: {}", e))?;

    Ok("Uploaded".into())
}

/// ------------------------------------------------------------
/// UPLOAD MULTIPLE FILES (folder recursive)
/// ------------------------------------------------------------
#[derive(Debug, serde::Deserialize)]
pub struct UploadManyPayload {
    pub entries: Vec<UploadPayload>,
}

#[tauri::command]
async fn upload_many(payload: UploadManyPayload) -> Result<String, String> {
    use aws_sdk_s3::primitives::ByteStream;

    let client = get_s3_client().await?;

    for f in payload.entries {
        let body = ByteStream::from_path(&f.local_path)
            .await
            .map_err(|e| format!("File error {}: {}", f.local_path, e))?;

        client
            .put_object()
            .bucket(&f.bucket)
            .key(&f.key)
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Upload failed for {}: {}", f.key, e))?;
    }

    Ok("All files uploaded".into())
}

/// ------------------------------------------------------------
/// DELETE OBJECT
/// ------------------------------------------------------------
#[tauri::command]
async fn delete_object(bucket: String, key: String) -> Result<String, String> {
    let client = get_s3_client().await?;

    client
        .delete_object()
        .bucket(bucket)
        .key(key)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    Ok("Deleted".into())
}

/// ------------------------------------------------------------
/// TAURI ENTRYPOINT
/// ------------------------------------------------------------
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            list_buckets,
            create_bucket,
            delete_bucket,
            get_bucket_details,
            list_objects,
            upload_file,
            upload_many,
            delete_object
        ])
        .run(tauri::generate_context!())
        .expect("error running tauri app");
}
