//! Motor privilegiado do instalador Roseus (`roseus-setup-engine`).
//!
//! Módulos da Onda 2 (armazenamento) e Onda 3 (configuração, boot e
//! orquestração). Todas as chamadas a ferramentas externas passam por
//! [`exec`] com argumentos em vetor, sem shell.

pub mod exec;
pub mod probe;
pub mod planner;
pub mod disk;
pub mod fs;
pub mod btrfs;
pub mod crypto;
pub mod lvm;
pub mod unpack;
pub mod mounts;
pub mod fstab;
pub mod storage;
