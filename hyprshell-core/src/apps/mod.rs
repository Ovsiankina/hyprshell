//! What run needs without its UI: the installed apps, how to start one, how
//! typed text is matched against them, sums, and the list of results.

pub mod entry;
pub mod exec;
pub mod rank;
pub mod sum;

pub use entry::App;
pub use rank::{MAX_APPS, Match, rank};
pub use sum::sum;
