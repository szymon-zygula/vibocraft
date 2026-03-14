#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ClientChannel {
    Inputs = 0,
    Session = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ServerChannel {
    Snapshots = 0,
    Session = 1,
}
