use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    pub rpc_url: String,
    pub chain_id: u64,
    pub private_key: String,

    #[serde(default)]
    pub default_slippage_bps: Option<u16>,

    pub addr_weth: String,
    pub addr_usdc: String,
    pub addr_uv3_router: String,
    pub addr_uv3_quoter: String,

    // Token symbol to address mapping
    #[serde(default)]
    pub token_addresses: HashMap<String, String>,

    #[serde(default)]
    pub http_port: Option<u16>,
}

impl AppConfig {
    /// Load configuration from command line argument or default paths
    /// Priority: CLI arg > default paths
    pub fn load() -> anyhow::Result<Self> {
        // Check for config path from command line argument (first non-executable arg)
        let config_path = std::env::args()
            .nth(1)
            .filter(|arg| !arg.starts_with("--")); // Ignore flags
        
        if let Some(path) = config_path {
            // Load from specified YAML file
            eprintln!("📄 Loading config from: {}", path);
            return Self::from_yaml(&path);
        }
        
        // Try default YAML paths
        let default_paths = [
            "config.yaml",
            "config.yml",
            ".config.yaml",
            ".config.yml",
        ];
        
        for path in &default_paths {
            if Path::new(path).exists() {
                eprintln!("📄 Loading config from: {}", path);
                return Self::from_yaml(path);
            }
        }
        
        // No config file found
        anyhow::bail!(
            "❌ Configuration file not found!\n\n\
             Please provide a config file:\n\
             1. Specify path: cargo run config.yaml\n\
             2. Or create one of: config.yaml, config.yml, .config.yaml, .config.yml\n\n\
             Example: cp config.example.yaml config.yaml"
        )
    }
    
    /// Load configuration from YAML file
    pub fn from_yaml<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("Failed to read config file '{}': {}", path.display(), e))?;
        
        let config: Self = serde_yaml::from_str(&content)
            .map_err(|e| anyhow::anyhow!("Failed to parse config file '{}': {}", path.display(), e))?;
        
        Ok(config)
    }
    
    /// Export configuration to YAML file
    pub fn to_yaml<P: AsRef<Path>>(&self, path: P) -> anyhow::Result<()> {
        let yaml = serde_yaml::to_string(self)?;
        std::fs::write(path.as_ref(), yaml)?;
        eprintln!("✅ Config exported to: {}", path.as_ref().display());
        Ok(())
    }
    
    /// Get the config file path (for display purposes)
    pub fn config_path() -> Option<PathBuf> {
        std::env::args()
            .nth(1)
            .filter(|arg| !arg.starts_with("--"))
            .map(PathBuf::from)
            .or_else(|| {
                ["config.yaml", "config.yml", ".config.yaml", ".config.yml"]
                    .iter()
                    .find(|p| Path::new(p).exists())
                    .map(|p| PathBuf::from(p))
            })
    }
}
