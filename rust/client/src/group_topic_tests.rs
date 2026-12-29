use super::{
    build_configured_swarm, prepare_put, BehaviourEvent, Keypair, Node, Protocols, RequestEvent,
    RequestMessage, SwarmEvent, SwarmOptions,
};
use dyapp_p2p_net::proto;
use libp2p::futures::StreamExt;

fn spawn_group_server(
    mut server: libp2p::Swarm<dyapp_p2p_net::Behaviour>,
) -> tokio::task::JoinHandle<()> {
    let first = prepare_put(&[7; 32], vec![1]).unwrap().record;
    let second = prepare_put(&[7; 32], vec![2]).unwrap().record;
    tokio::spawn(async move {
        loop {
            let event = server.select_next_some().await;
            let SwarmEvent::Behaviour(BehaviourEvent::Mailbox(RequestEvent::Message {
                message:
                    RequestMessage::Request {
                        request, channel, ..
                    },
                ..
            })) = event
            else {
                continue;
            };
            let proto::mailbox_request::Request::GroupFetch(fetch) = request.request.unwrap()
            else {
                panic!("unexpected mailbox request");
            };
            let (envelopes, more, next_seq) = match fetch.after_seq {
                0 => (vec![first.clone()], true, 1),
                1 => (vec![second.clone()], false, 2),
                2 => (Vec::new(), true, 2),
                _ => (Vec::new(), false, 0),
            };
            let response = proto::MailboxResponse {
                status: proto::Status::Ok.into(),
                envelopes,
                more,
                next_seq,
                ..Default::default()
            };
            server
                .behaviour_mut()
                .mailbox
                .send_response(channel, response)
                .unwrap();
        }
    })
}

#[tokio::test]
async fn group_pages_validate_progress_and_topic() {
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let task = spawn_group_server(server);
    let mut node = Node::connect(address, std::sync::Arc::new(Protocols::public()))
        .await
        .unwrap();
    assert!(node.fetch_group(&[7; 31], 0, 2).await.is_err());
    assert!(node.fetch_group(&[7; 32], 0, 0).await.is_err());
    let first = node.fetch_group(&[7; 32], 0, 2).await.unwrap();
    assert_eq!(first.envelopes[0].ciphertext, [1]);
    assert_eq!(first.next_seq, Some(1));
    assert!(first.more);
    let second = node.fetch_group(&[7; 32], 1, 2).await.unwrap();
    assert_eq!(second.envelopes[0].ciphertext, [2]);
    assert!(!second.more);
    assert!(node.fetch_group(&[7; 32], 2, 2).await.is_err());
    assert!(node.fetch_group(&[8; 32], 0, 2).await.is_err());
    assert!(!task.is_finished());
    task.abort();
}
