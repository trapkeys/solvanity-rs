use ed25519_dalek::{SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use rusqlite::{params, Connection};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH, Instant};
use bs58;

const TARGETS: &[&str] = &["pump", "bonk", "bags", "jups", "moon"];
const NUM_THREADS: usize = 8;
const BATCH_SIZE: usize = 1000;

static TOTAL_GENERATED: AtomicU64 = AtomicU64::new(0);
static FOUND_COUNT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct VanityGenerator {
    db: Arc<Mutex<Connection>>,
    start_time: Instant,
}

impl VanityGenerator {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open("vanity_keys.db")?;
        
        conn.execute(
            "CREATE TABLE IF NOT EXISTS keypairs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                suffix TEXT NOT NULL,
                public_key TEXT NOT NULL,
                private_key TEXT NOT NULL,
                timestamp INTEGER NOT NULL
            )",
            [],
        )?;
        
        Ok(VanityGenerator {
            db: Arc::new(Mutex::new(conn)),
            start_time: Instant::now(),
        })
    }
    
    fn check_suffix(address: &str) -> Option<&'static str> {
        if address.len() < 4 {
            return None;
        }
        
        let suffix = &address[address.len() - 4..];
        TARGETS.iter().find(|&&target| suffix == target).copied()
    }
    
    fn save_to_db(&self, suffix: &str, public_key: &str, private_key: &str) {
        let db = self.db.lock().unwrap();
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let _ = db.execute(
            "INSERT INTO keypairs (suffix, public_key, private_key, timestamp) 
             VALUES (?1, ?2, ?3, ?4)",
            params![suffix, public_key, private_key, timestamp],
        );
    }
    
    fn worker(&self, thread_id: usize) {
        let mut csprng = OsRng;
        
        loop {
            for _ in 0..BATCH_SIZE {
                // Generate a new signing key (private key)
                let signing_key = SigningKey::generate(&mut csprng);
                
                // Get the verifying key (public key)
                let verifying_key = signing_key.verifying_key();
                
                // Convert public key to base58
                let public_key_bytes = verifying_key.to_bytes();
                let public_key_base58 = bs58::encode(public_key_bytes).into_string();
                
                if let Some(suffix) = Self::check_suffix(&public_key_base58) {
                    // Create Solana-compatible private key (64 bytes: secret + public)
                    let secret_bytes = signing_key.to_bytes();
                    let mut full_private = [0u8; 64];
                    full_private[..32].copy_from_slice(&secret_bytes);
                    full_private[32..].copy_from_slice(&public_key_bytes);
                    let private_key_base58 = bs58::encode(full_private).into_string();
                    
                    println!(
                        "[Thread {}] Found match! Suffix: {}, Public: {}",
                        thread_id, suffix, public_key_base58
                    );
                    
                    self.save_to_db(suffix, &public_key_base58, &private_key_base58);
                    FOUND_COUNT.fetch_add(1, Ordering::Relaxed);
                }
                
                let total = TOTAL_GENERATED.fetch_add(1, Ordering::Relaxed) + 1;
                
                if total % 1_000_000 == 0 {
                    let elapsed = self.start_time.elapsed().as_secs_f64();
                    let rate = total as f64 / elapsed;
                    let found = FOUND_COUNT.load(Ordering::Relaxed);
                    
                    println!(
                        "Generated: {} | Found: {} | Rate: {:.0} keys/sec",
                        total, found, rate
                    );
                    
                    if total % 100_000_000 == 0 {
                        println!("100M milestone: {:.2} seconds", elapsed);
                    }
                }
            }
        }
    }
    
    fn run(self) {
        println!("Starting Solana vanity address generator with {} threads...", NUM_THREADS);
        
        let handles: Vec<_> = (0..NUM_THREADS)
            .map(|i| {
                let generator = self.clone();
                thread::spawn(move || {
                    generator.worker(i);
                })
            })
            .collect();
        
        for handle in handles {
            handle.join().unwrap();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let generator = VanityGenerator::new()?;
    generator.run();
    Ok(())
}
