use super::*;

/// The launch `variables` ask for.
fn launch(variables: &[(&str, &str)]) -> Result<Option<Launch>, LaunchError> {
    Launch::from_variables(|name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| (*value).to_owned())
    })
}

fn opening(variables: &[(&str, &str)]) -> Opening {
    let launch = launch(variables).expect("valid variables");
    launch.expect("an online game").opening
}

fn address(text: &str) -> SocketAddr {
    text.parse().expect("a socket address")
}

#[test]
fn no_variables_leave_the_game_offline() {
    assert_eq!(launch(&[]), Ok(None));
    assert_eq!(
        launch(&[("CATAN_NAME", "Ann"), ("CATAN_HOST", " ")]),
        Ok(None)
    );
}

#[test]
fn a_host_opens_the_default_port_another_port_or_one_interface() {
    let host = |value| opening(&[("CATAN_HOST", value)]);
    let at = |text| Opening::Host {
        address: address(text),
    };
    assert_eq!(host("1"), at("0.0.0.0:7878"));
    assert_eq!(host("9000"), at("0.0.0.0:9000"));
    assert_eq!(host("127.0.0.1:9000"), at("127.0.0.1:9000"));
    assert_eq!(host("127.0.0.1"), at("127.0.0.1:7878"));
}

#[test]
fn a_join_names_the_hosts_address_and_a_host_can_start_itself() {
    let joined = launch(&[
        ("CATAN_JOIN", "192.168.1.20:9000"),
        ("CATAN_NAME", " Bob "),
        ("CATAN_START", "3"),
    ]);
    assert_eq!(
        joined,
        Ok(Some(Launch {
            opening: Opening::Join {
                address: address("192.168.1.20:9000"),
            },
            name: "Bob".to_owned(),
            start_at: Some(3),
        }))
    );
}

#[test]
fn a_variable_that_makes_no_sense_is_named_in_the_error() {
    for variables in [
        [("CATAN_JOIN", "nowhere")],
        [("CATAN_HOST", "yes please")],
        [("CATAN_HOST", "70000")],
    ] {
        let [(variable, value)] = variables;
        let error = launch(&variables).expect_err("an invalid value");
        assert!(error.to_string().starts_with(variable), "{error}");
        assert!(error.to_string().contains(value), "{error}");
    }
    let error = launch(&[("CATAN_HOST", "1"), ("CATAN_START", "three")]);
    assert!(error.unwrap_err().to_string().starts_with("CATAN_START"));
}
