use mago_database::file::FileId;

use crate::Server;
use crate::domain::FoldRange;

impl Server {
    pub fn get_folding_ranges(&mut self, file_id: FileId) -> Vec<FoldRange> {
        self.file_analysis_for(file_id).map(|analysis| analysis.fold_ranges.clone()).unwrap_or_default()
    }
}
