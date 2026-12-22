//! Loopback HTTP for the offline tests. Close each response to keep the
//! exchange deterministic even when clients reuse their connection pool.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    thread::{self, JoinHandle},
    time::Duration,
};

pub struct Server {
    address: SocketAddr,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    pub fn new(
        mut respond: impl FnMut(&str, &str, &[u8]) -> (u16, Vec<u8>) + Send + 'static,
    ) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            for incoming in listener.incoming() {
                let mut stream = incoming.unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut request = String::new();
                if reader.read_line(&mut request).unwrap() == 0 {
                    break;
                }
                let mut headers = String::new();
                while reader.read_line(&mut headers).unwrap() > 0 && !headers.ends_with("\r\n\r\n")
                {
                }
                let len = headers
                    .lines()
                    .find_map(|line| {
                        let (key, value) = line.split_once(':')?;
                        key.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                assert!(len < 1024 * 1024);
                let mut body = vec![0; len];
                reader.read_exact(&mut body).unwrap();
                let target = request.split_whitespace().nth(1).unwrap();
                let (status, data) = respond(target, &headers, &body);
                let reply = format!(
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    data.len()
                );
                let _ = stream
                    .write_all(reply.as_bytes())
                    .and_then(|_| stream.write_all(&data));
            }
        });
        Self {
            address,
            worker: Some(worker),
        }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = TcpStream::connect(self.address);
        let result = self.worker.take().unwrap().join();
        if !thread::panicking() {
            result.unwrap();
        }
    }
}

impl crate::Client {
    pub fn create_test_profile(&self, name: &str, pin: &str) -> crate::Result<String> {
        #[derive(serde::Deserialize)]
        struct Created {
            id: String,
        }
        let profile: Created =
            self.post(&["profiles"], serde_json::json!({"name":name,"pin":pin}))?;
        Ok(profile.id)
    }
    pub fn delete_test_profile(&self, id: &str) -> crate::Result<()> {
        self.mutate(reqwest::Method::DELETE, &["profiles", id], None)
    }
}
