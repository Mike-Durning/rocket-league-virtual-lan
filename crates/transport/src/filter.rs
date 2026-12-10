pub fn room_octet(room_id: &str) -> u8 {
    room_id
        .as_bytes()
        .iter()
        .fold(0u8, |a, b| a.wrapping_mul(31).wrapping_add(*b))
}
/// Permit ARP and unfragmented game UDP only within this room's virtual subnet.
/// Reject other EtherTypes, non-session sources, TCP/file shares and low ports.
pub fn allowed_frame(frame: &[u8], octet: u8, slot: u8) -> bool {
    if slot >= 8 || !(42..=1514).contains(&frame.len()) {
        return false;
    }
    let source = [10, 203, octet, slot + 1];
    (match &frame[12..14] {
        [0x08, 0x06] => {
            frame[14..22] == [0, 1, 8, 0, 6, 4, 0, 1] || frame[14..22] == [0, 1, 8, 0, 6, 4, 0, 2]
        }
        [0x08, 0x00] => {
            let ip = &frame[14..];
            let ihl = ((ip[0] & 15) * 4) as usize;
            if ip[0] >> 4 != 4
                || ihl < 20
                || ip.len() < ihl + 8
                || ip[9] != 17
                || ip[6] & 0x3f != 0
                || ip[7] != 0
            {
                return false;
            }
            let len = u16::from_be_bytes([ip[2], ip[3]]) as usize;
            if len < ihl + 8 || len > ip.len() || ip[12..16] != source {
                return false;
            }
            let dst = &ip[16..20];
            let destination_ok = dst == [255, 255, 255, 255]
                || (dst[..3] == source[..3] && (dst[3] == 255 || (1..=8).contains(&dst[3])));
            let src_port = u16::from_be_bytes([ip[ihl], ip[ihl + 1]]);
            let dst_port = u16::from_be_bytes([ip[ihl + 2], ip[ihl + 3]]);
            destination_ok && src_port >= 1024 && dst_port >= 1024
        }
        _ => false,
    }) && if frame[12..14] == [8, 6] {
        frame[28..32] == source && (frame[38..41] == source[..3] || frame[38..42] == [0, 0, 0, 0])
    } else {
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_other_protocols_and_spoofing() {
        assert!(!allowed_frame(&[0; 60], 1, 0));
        let mut f = [0u8; 60];
        f[12..14].copy_from_slice(&[8, 0]);
        f[14] = 0x45;
        f[16..18].copy_from_slice(&46u16.to_be_bytes());
        f[23] = 17;
        f[26..30].copy_from_slice(&[10, 203, 1, 1]);
        f[30..34].copy_from_slice(&[10, 203, 1, 2]);
        f[34..36].copy_from_slice(&7777u16.to_be_bytes());
        f[36..38].copy_from_slice(&7777u16.to_be_bytes());
        assert!(allowed_frame(&f, 1, 0));
        assert!(!allowed_frame(&f, 1, 1));
        f[23] = 6;
        assert!(!allowed_frame(&f, 1, 0));
    }
}
