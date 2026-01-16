use serde::Deserialize;
use regex::Regex;
use std::error::Error;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub title: String,
    pub year: String,
    pub poster_data: Option<Vec<u8>>,
    pub description: String,
    pub filename: Option<String>,  // For MIME type detection
}

#[derive(Deserialize, Debug)]
struct ItunesResponse {
    #[serde(rename = "resultCount")]
    result_count: usize,
    results: Vec<ItunesResult>,
}

#[derive(Deserialize, Debug)]
struct ItunesResult {
    #[serde(rename = "trackName")]
    track_name: Option<String>,
    #[serde(rename = "collectionName")]
    collection_name: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(rename = "artworkUrl100")]
    artwork_url: Option<String>,
    #[serde(rename = "longDescription")]
    long_description: Option<String>,
}

#[derive(Deserialize, Debug)]
struct ImdbResponse {
    d: Option<Vec<ImdbNode>>,
}

#[derive(Deserialize, Debug)]
struct ImdbNode {
    l: String, // Label (Title)
    y: Option<i32>, // Year
    i: Option<ImdbImage>, // Image
    qid: Option<String>, // Type (movie, tvSeries, etc)
}

#[derive(Deserialize, Debug)]
struct ImdbImage {
    imageUrl: String,
}

pub struct MetadataFetcher;

impl MetadataFetcher {
    /// Remove common torrentjunk from filename to get a clean search query
    pub fn clean_filename(filename: &str) -> String {
        let mut clean = filename.to_string();
        
        // Remove file extension
        if let Some(idx) = clean.rfind('.') {
            if idx > 0 {
                clean = clean[..idx].to_string();
            }
        }

        // Replace dots and underscores with spaces
        clean = clean.replace('.', " ").replace('_', " ");

        // Regex to identify junk
        let re = Regex::new(r"(?i)\b(19\d{2}|20\d{2}|21\d{2}|720p|1080p|2160p|4k|web-dl|webrip|bluray|rip|hdtv|x264|x265|hevc|aac|ac3|dts|rus|eng|ukr|multi|sub|telecine|cam|ts)\b.*").unwrap();
        
        if let Some(mat) = re.find(&clean) {
            clean = clean[..mat.start()].to_string();
        }

        // Trim
        clean.trim().to_string()
    }

    /// Fetch metadata from iTunes Search API, falling back to IMDb Suggestion API
    pub fn fetch_metadata(query: &str) -> Result<MediaInfo, Box<dyn Error>> {
        let clean_query = Self::clean_filename(query); // Ensure we use the cleaned name for logic
        // But the input `query` might already be cleaned by the caller? 
        // Window.rs calls clean_filename BEFORE calling fetch_metadata. 
        // So `query` here IS the clean title (e.g., "Icefall").
        
        // 1. Try iTunes URL
        let itunes_url = format!("https://itunes.apple.com/search?term={}&media=movie&limit=1", query);
        info!("Fetching metadata from: {}", itunes_url);

        if let Ok(resp) = reqwest::blocking::get(&itunes_url) {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<ItunesResponse>() {
                    if json.result_count > 0 && !json.results.is_empty() {
                         let result = &json.results[0];
                        
                        let title = result.track_name.clone().or(result.collection_name.clone()).unwrap_or(query.to_string());
                        
                        let year = result.release_date.clone()
                            .map(|d| d.chars().take(4).collect::<String>())
                            .unwrap_or("????".to_string());

                        let description = result.long_description.clone().unwrap_or("No description available.".to_string());

                        // Get poster
                        let mut poster_data = None;
                        if let Some(url) = &result.artwork_url {
                            let high_res_url = url.replace("100x100bb", "600x600bb");
                            if let Ok(img_resp) = reqwest::blocking::get(&high_res_url) {
                                if img_resp.status().is_success() {
                                    poster_data = Some(img_resp.bytes().unwrap_or_default().to_vec());
                                }
                            }
                        }

                        return Ok(MediaInfo {
                            title,
                            year,
                            poster_data,
                            description,
                            filename: None,
                        });
                    }
                }
            }
        }

        // 2. Fallback to IMDb Suggestion API
        // Endpoint: https://v2.sg.media-imdb.com/suggestion/{first_char}/{query}.json
        if let Some(first_char) = query.chars().next() {
            let first_char_lower = first_char.to_lowercase().to_string();
            let encoded_query = urlencoding::encode(query); 
            // NOTE: We verified curl works with spaces replaced by %20 (encoded).
            
            let imdb_url = format!("https://v2.sg.media-imdb.com/suggestion/{}/{}.json", first_char_lower, encoded_query);
            info!("Fetching metadata from fallback (IMDb): {}", imdb_url);

            if let Ok(resp) = reqwest::blocking::get(&imdb_url) {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<ImdbResponse>() {
                        if let Some(results) = json.d {
                            if !results.is_empty() {
                                // Find first movie or tv-series
                                let best_match = results.iter().find(|r| {
                                     let q = r.qid.as_deref().unwrap_or("");
                                     q == "movie" || q == "feature" || q == "tvSeries" || q == "tvMiniSeries"
                                }).or(Some(&results[0])); // Or just take the first one
                                
                                if let Some(result) = best_match {
                                    let title = result.l.clone();
                                    let year = result.y.map(|y| y.to_string()).unwrap_or("????".to_string());
                                    
                                    let mut poster_data = None;
                                    if let Some(img) = &result.i {
                                        // IMDb images are often high res by default or resizable via URL hacking, but default is usually OK for thumbnail
                                        if let Ok(img_resp) = reqwest::blocking::get(&img.imageUrl) {
                                            if img_resp.status().is_success() {
                                                poster_data = Some(img_resp.bytes().unwrap_or_default().to_vec());
                                            }
                                        }
                                    }

                                    return Ok(MediaInfo {
                                        title,
                                        year,
                                        poster_data,
                                        description: "Description not available via public API.".to_string(),
                                        filename: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }


        // Final Fallback: Use the query (cleaned filename) as the title
        warn!("All API searches failed. Using filename fallback.");
        
        Ok(MediaInfo {
            title: query.to_string(),
            year: "????".to_string(),
            poster_data: None, 
            description: "No metadata found online. Showing basic file info.".to_string(),
            filename: None,
        })
    }
}
