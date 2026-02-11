use crate::AppResult;

#[derive(Default, Clone)]
pub struct TunnelService;

impl TunnelService {
    pub async fn healthcheck(&self) -> AppResult<()> {
        Ok(())
    }
}
