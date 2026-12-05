use anchor_parser::declare_program;
use base64::{Engine, engine::general_purpose::STANDARD};

declare_program!("idls/bytemuck_event.json");

use bytemuck_event::{events::Deposited, utils::Event};

const DEPOSITOR: [u8; 32] = [1; 32];
const MINT: [u8; 32] = [2; 32];
const AMOUNT: u64 = 42_000;
const CPI_EVENT_TAG: [u8; 8] = [228, 69, 165, 46, 81, 203, 154, 29];

fn event_data() -> Vec<u8> {
    let mut data = Deposited::DISCRIMINATOR.to_vec();
    data.extend_from_slice(&DEPOSITOR);
    data.extend_from_slice(&MINT);
    data.extend_from_slice(&AMOUNT.to_le_bytes());
    data
}

fn assert_deposit(event: &Deposited) {
    assert_eq!(event.depositor.to_bytes(), DEPOSITOR);
    assert_eq!(event.mint.to_bytes(), MINT);
    assert_eq!(event.amount, AMOUNT);
}

#[test]
fn decodes_bytemuck_event_from_program_and_cpi_logs() {
    let data = event_data();
    let log = format!("Program data: {}", STANDARD.encode(&data));
    let cpi_data = [CPI_EVENT_TAG.as_slice(), &data].concat();
    let cpi_log = bs58::encode(cpi_data).into_string();

    for events in [
        Deposited::from_logs([&log]),
        Deposited::from_cpi_logs([&cpi_log]),
    ] {
        let [event] = events.as_slice() else {
            panic!("expected one Deposited event");
        };
        assert_deposit(event);
    }

    for events in [Event::from_logs([&log]), Event::from_cpi_logs([&cpi_log])] {
        let [Event::Deposited(event)] = events.as_slice() else {
            panic!("expected one wrapped Deposited event");
        };
        assert_deposit(event);
    }
}

#[test]
fn rejects_bytemuck_event_with_wrong_discriminator_or_payload_size() {
    let data = event_data();
    let mut wrong_discriminator = data.clone();
    wrong_discriminator[0] ^= 1;
    let mut oversized = data.clone();
    oversized.push(0);

    for invalid in [&data[..data.len() - 1], &oversized, &wrong_discriminator] {
        let log = format!("Program data: {}", STANDARD.encode(invalid));
        let cpi_log = bs58::encode([CPI_EVENT_TAG.as_slice(), invalid].concat()).into_string();

        assert!(Deposited::from_logs([&log]).is_empty());
        assert!(Event::from_logs([&log]).is_empty());
        assert!(Deposited::from_cpi_logs([&cpi_log]).is_empty());
        assert!(Event::from_cpi_logs([&cpi_log]).is_empty());
    }
}
