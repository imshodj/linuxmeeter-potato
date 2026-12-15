//! The few OSC 1.0 messages the plugin racks speak (see `fx.rs`): plain
//! messages with string and int32 arguments, no bundles, no timetags.

#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Str(String),
    Int(i32),
    /// Any argument type we have no use for, kept so positions stay right.
    Other,
}

impl Arg {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Arg::Str(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub addr: String,
    pub args: Vec<Arg>,
}

impl Message {
    pub fn str_arg(&self, i: usize) -> Option<&str> {
        self.args.get(i).and_then(Arg::as_str)
    }
}

/// Strings are NUL-terminated and padded to a multiple of four bytes.
fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    let pad = 4 - s.len() % 4;
    out.extend(std::iter::repeat_n(0u8, pad));
}

/// A message with string arguments only, which is all we ever send.
pub fn encode(addr: &str, args: &[&str]) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    put_str(&mut out, addr);
    put_str(&mut out, &format!(",{}", "s".repeat(args.len())));
    for a in args {
        put_str(&mut out, a);
    }
    out
}

fn take_str(buf: &[u8], pos: &mut usize) -> Option<String> {
    let rest = buf.get(*pos..)?;
    let len = rest.iter().position(|&b| b == 0)?;
    let s = std::str::from_utf8(&rest[..len]).ok()?.to_string();
    *pos += (len / 4 + 1) * 4;
    Some(s)
}

fn take_4(buf: &[u8], pos: &mut usize) -> Option<[u8; 4]> {
    let b: [u8; 4] = buf.get(*pos..*pos + 4)?.try_into().ok()?;
    *pos += 4;
    Some(b)
}

/// Parse one message. Anything malformed, or a bundle, is `None`.
pub fn decode(buf: &[u8]) -> Option<Message> {
    let mut pos = 0;
    let addr = take_str(buf, &mut pos)?;
    if !addr.starts_with('/') {
        return None;
    }
    // A message with no type tag string at all is legal OSC 1.0: no args.
    if pos >= buf.len() {
        return Some(Message { addr, args: Vec::new() });
    }
    let tags = take_str(buf, &mut pos)?;
    let tags = tags.strip_prefix(',')?;
    let mut args = Vec::with_capacity(tags.len());
    for t in tags.chars() {
        args.push(match t {
            's' | 'S' => Arg::Str(take_str(buf, &mut pos)?),
            'i' => Arg::Int(i32::from_be_bytes(take_4(buf, &mut pos)?)),
            'f' | 'c' | 'r' | 'm' => {
                take_4(buf, &mut pos)?;
                Arg::Other
            }
            'h' | 'd' | 't' => {
                take_4(buf, &mut pos)?;
                take_4(buf, &mut pos)?;
                Arg::Other
            }
            'b' => {
                let len = u32::from_be_bytes(take_4(buf, &mut pos)?) as usize;
                pos += len.div_ceil(4) * 4;
                Arg::Other
            }
            'T' | 'F' | 'N' | 'I' => Arg::Other,
            _ => return None,
        });
    }
    Some(Message { addr, args })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_padded_to_four_bytes_including_the_nul() {
        // "/abc" is exactly four bytes, so it still gets a full word of NULs.
        let b = encode("/abc", &[]);
        assert_eq!(&b[..8], b"/abc\0\0\0\0");
        assert_eq!(&b[8..], b",\0\0\0");
        assert_eq!(b.len() % 4, 0);
    }

    #[test]
    fn encode_then_decode_round_trips() {
        let b = encode("/nsm/client/open", &["/home/joe/.config/linuxmeeter/fx/lm.fx.s1", "Mic", "lm.fx.s1"]);
        let m = decode(&b).expect("decodes");
        assert_eq!(m.addr, "/nsm/client/open");
        assert_eq!(m.str_arg(0), Some("/home/joe/.config/linuxmeeter/fx/lm.fx.s1"));
        assert_eq!(m.str_arg(2), Some("lm.fx.s1"));
    }

    /// What Carla sends first: `/nsm/server/announce sssiii`.
    #[test]
    fn decodes_ints_between_strings() {
        let mut b = Vec::new();
        put_str(&mut b, "/nsm/server/announce");
        put_str(&mut b, ",sssiii");
        put_str(&mut b, "Carla-Rack");
        put_str(&mut b, ":switch:optional-gui:");
        put_str(&mut b, "carla-rack");
        for n in [1i32, 2, 4242] {
            b.extend_from_slice(&n.to_be_bytes());
        }
        let m = decode(&b).expect("decodes");
        assert_eq!(m.str_arg(1), Some(":switch:optional-gui:"));
        assert_eq!(m.args[5], Arg::Int(4242));
    }

    #[test]
    fn no_type_tags_means_no_args() {
        let m = decode(b"/nsm/client/gui_is_shown\0\0\0\0").expect("decodes");
        assert!(m.args.is_empty());
        let m = decode(&encode("/nsm/client/gui_is_hidden", &[])).expect("decodes");
        assert!(m.args.is_empty());
    }

    #[test]
    fn garbage_and_truncation_are_rejected() {
        assert!(decode(b"#bundle\0").is_none());
        assert!(decode(b"").is_none());
        let b = encode("/reply", &["/nsm/client/open", "OK"]);
        assert!(decode(&b[..b.len() - 4]).is_none());
    }
}
