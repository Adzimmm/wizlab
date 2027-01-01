//! Fetching a page or a file. macOS and Windows come with curl; Android does not, so there it is done here.

use crate::files::Res;
use crate::proc::Halt;
use std::io::{Read, Write};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

/// Only https, also after being sent on to another place. Gives the address that answered in the end.
pub fn get(url: &str, agent: &str, head: &[(&str, &str)], secs: u64, most: u64, halt: &Halt, to: &mut dyn Write) -> Res<String> {
    use ureq::ResponseExt;
    let a: ureq::Agent = ureq::Agent::config_builder().https_only(true).max_redirects(5).timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(secs))).user_agent(agent).build().into();
    let q = head.iter().fold(a.get(url), |q, (k, v)| q.header(*k, *v));
    let r = q.call().map_err(|e| match e {
        ureq::Error::StatusCode(n) => format!("error: {n}"),
        e => e.to_string(),
    })?;
    let at = r.get_uri().to_string();
    let mut body = r.into_body().into_reader();
    let (mut b, mut all) = (vec![0; 1 << 16], 0);
    loop {
        if halt.load(Relaxed) {
            return Err(crate::proc::HALTED.into());
        }
        let n = body.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(at);
        }
        all += n as u64;
        if all > most {
            return Err("It is too large.".into());
        }
        to.write_all(&b[..n]).map_err(|e| e.to_string())?;
    }
}
