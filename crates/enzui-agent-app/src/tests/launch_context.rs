use super::super::*;

const APP: &str = "dev.enzim.ClaimContextFixture";
const ROLE: &str = "ENZUI_CLAIM_CONTEXT_FIXTURE";
const ACK: &str = "ENZUI_CLAIM_CONTEXT_ACK";

#[test]
fn desktop_claim_fixture() {
    let Ok(expectation) = std::env::var(ROLE) else {
        return;
    };
    let claim = claim_desktop(APP, ApplicationIntent::Activate);
    let observed = match claim {
        Ok(DesktopClaim::Forwarded) => "forwarded",
        Ok(DesktopClaim::Owner(_)) => "owner",
        Ok(DesktopClaim::Independent) => "independent",
        Err(ApplicationServiceError::InvalidRequest) => "invalid",
        Err(error) => panic!("desktop claim failed: {error}"),
    };
    assert_eq!(observed, expectation);
    if expectation == "owner" {
        assert_eq!(
            std::env::var("DESKTOP_STARTUP_ID").unwrap(),
            "retained-startup"
        );
    }
    std::fs::write(std::env::var_os(ACK).unwrap(), expectation).unwrap();
}

// Queue activation before the subscription exists to exercise the startup race.
