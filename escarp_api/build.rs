// SPDX-License-Identifier: AGPL-3.0-only

// Embedded migrations must be rebuilt when the migrations directory changes.
fn main() {
    println!("cargo:rerun-if-changed=../migrations");
}
