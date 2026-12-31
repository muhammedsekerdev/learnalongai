//! LearnAlongAI without Kuana: the packs' format (`packs`), what the user knows
//! and when it comes back (`progress`), which question comes next (`choose`),
//! the Ninja exam (`exam`), which topics a piece of code is about (`matching`),
//! an agent's changes cut into pieces to read (`changes`) and what of them is
//! left out because it may hold a password (`private`). Nothing here touches a
//! file, the clock or the network, so all of it is tested on any computer.

pub mod changes;
pub mod choose;
pub mod exam;
pub mod matching;
pub mod packs;
pub mod private;
pub mod progress;
