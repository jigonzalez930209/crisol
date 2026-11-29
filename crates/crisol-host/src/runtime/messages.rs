//! Protocol message handling. This layer is egui-free.

use crate::data::dataset_from_columns;
use crate::protocol::{Message, Request, Response};

use super::{Host, HostEvent};

impl Host {
    /// Handle one protocol message and return the response message.
    pub fn handle(&mut self, message: Message) -> Message {
        match message {
            Message::Hello { version, .. } => {
                if version > crate::protocol::PROTOCOL_VERSION {
                    Message::Error {
                        message: format!("unsupported protocol version {version}"),
                    }
                } else {
                    Message::Response {
                        id: 0,
                        response: Response::Ok,
                    }
                }
            }
            Message::Request { id, request } => {
                let response = match request {
                    Request::ApplyPatch { patch } => match self.apply(&patch) {
                        Ok(()) => Response::Ok,
                        Err(error) => Response::Error {
                            message: error.to_string(),
                        },
                    },
                    Request::GetSpec => Response::Spec {
                        spec: self.json.clone(),
                    },
                    Request::RunCommand { id } => {
                        self.push_event(HostEvent::Command { id });
                        Response::Ok
                    }
                    Request::SetData { name, columns } => {
                        match self.try_set_dataset(name, dataset_from_columns(columns)) {
                            Ok(()) => Response::Ok,
                            Err(error) => Response::Error {
                                message: error.to_string(),
                            },
                        }
                    }
                    Request::Reload => {
                        if self.source.is_some() && self.reload_if_changed() {
                            Response::Ok
                        } else {
                            Response::Error {
                                message: "no changed source to reload".to_owned(),
                            }
                        }
                    }
                    _ => Response::Error {
                        message: "unsupported request".to_owned(),
                    },
                };
                Message::Response { id, response }
            }
            Message::Patch { patch } => match self.apply(&patch) {
                Ok(()) => Message::Response {
                    id: 0,
                    response: Response::Ok,
                },
                Err(error) => Message::Error {
                    message: error.to_string(),
                },
            },
            Message::Data { name, columns } => match self.try_set_dataset(name, dataset_from_columns(columns)) {
                Ok(()) => Message::Response {
                    id: 0,
                    response: Response::Ok,
                },
                Err(error) => Message::Error {
                    message: error.to_string(),
                },
            },
            Message::Response { .. } | Message::Event { .. } | Message::Error { .. } => Message::Error {
                message: "the host cannot consume this message".to_owned(),
            },
            _ => Message::Error {
                message: "unsupported message".to_owned(),
            },
        }
    }
}
