//! What a replay keeps of a chat line or private message of the cluster.

use super::text;
use crate::model::ClusterSaid;

pub(super) fn redact(said: &mut ClusterSaid) {
    match said {
        ClusterSaid::Chat(line) => {
            for span in &mut line.spans {
                span.text = text(&span.text);
            }
        }
        ClusterSaid::Whisper(whisper) | ClusterSaid::Whispered { whisper, .. } => {
            whisper.message = text(&whisper.message);
        }
    }
}
