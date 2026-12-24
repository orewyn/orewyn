#![no_main]

orewyn_fuzz::packet_target!(orewyn::protocol::generated::login::Serverbound);
