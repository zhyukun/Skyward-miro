//! Reading a page for the browser pages, on a thread of its own so the
//! screen stays live while the server answers.

use anyhow::Result;
use skyward_net::browse::{self, Page};
use skyward_net::http::{self, Servers};

pub enum Event {
    /// The address asked for, and the page read there or why it could not be.
    Fetched(String, Result<Page, String>),
}

pub struct Worker {
    worker: skyward_sys::worker::Worker<Event>,
}

impl Worker {
    pub fn start(url: String, servers: Servers, ua: String) -> Result<Worker> {
        let worker = skyward_sys::worker::Worker::start("browse", move |teller| {
            let page = browse::open(&http::agent(servers.clone()), &url, &ua).map_err(|e| format!("{e:#}"));
            teller.tell(Event::Fetched(url, page));
        })?;
        Ok(Worker { worker })
    }

    pub fn events(&self) -> Vec<Event> {
        self.worker.events()
    }

    pub fn fd(&self) -> std::os::fd::RawFd {
        self.worker.fd()
    }
}
