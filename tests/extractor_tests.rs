use context_slice::extractor::{Language, SymbolKind};
use context_slice::lang::extract_symbols;

#[test]
fn test_rust_symbol_extraction() {
    let code = r#"
use std::collections::HashMap;

/// Order model
pub struct Order {
    pub id: u64,
    pub total: f64,
}

pub enum OrderStatus {
    Pending,
    Completed,
}

pub trait Payable {
    fn pay(&self) -> bool;
}

impl Order {
    pub fn new(id: u64, total: f64) -> Self {
        Order { id, total }
    }

    pub fn validate(&self) -> bool {
        self.total > 0.0
    }
}

pub fn process_order(order: Order) -> bool {
    if order.validate() {
        send_notification();
        true
    } else {
        false
    }
}

fn send_notification() {
    println!("Notification sent");
}
"#;

    let symbols = extract_symbols("src/order.rs", code);
    assert!(!symbols.is_empty());

    let sym_names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(sym_names.contains(&"Order"));
    assert!(sym_names.contains(&"OrderStatus"));
    assert!(sym_names.contains(&"Payable"));
    assert!(sym_names.contains(&"new"));
    assert!(sym_names.contains(&"validate"));
    assert!(sym_names.contains(&"process_order"));
    assert!(sym_names.contains(&"send_notification"));

    let proc_sym = symbols.iter().find(|s| s.name == "process_order").unwrap();
    assert_eq!(proc_sym.kind, SymbolKind::Function);
    assert!(proc_sym.calls.contains(&"validate".to_string()));
    assert!(proc_sym.calls.contains(&"send_notification".to_string()));
    assert!(proc_sym.type_refs.contains(&"Order".to_string()));

    let order_sym = symbols.iter().find(|s| s.name == "Order").unwrap();
    assert_eq!(order_sym.kind, SymbolKind::Struct);
    assert!(order_sym.doc_comment.as_ref().unwrap().contains("Order model"));

    let method_sym = symbols.iter().find(|s| s.name == "validate").unwrap();
    assert_eq!(method_sym.kind, SymbolKind::Method);
    assert_eq!(method_sym.parent.as_deref(), Some("Order"));
}

#[test]
fn test_go_symbol_extraction() {
    let code = r#"
package main

import (
    "fmt"
    "time"
)

type Account struct {
    ID      int64
    Balance float64
}

type BankService interface {
    Transfer(from, to int64, amount float64) error
}

func (a *Account) Withdraw(amount float64) bool {
    if a.Balance >= amount {
        a.Balance -= amount
        return true
    }
    return false
}

func ProcessTransfer(acc *Account, amount float64) error {
    if acc.Withdraw(amount) {
        logAudit()
        return nil
    }
    return fmt.Errorf("insufficient funds")
}

func logAudit() {
    println("audit logged")
}
"#;

    let symbols = extract_symbols("service.go", code);
    let sym_names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();

    assert!(sym_names.contains(&"Account"));
    assert!(sym_names.contains(&"BankService"));
    assert!(sym_names.contains(&"Withdraw"));
    assert!(sym_names.contains(&"ProcessTransfer"));
    assert!(sym_names.contains(&"logAudit"));

    let iface = symbols.iter().find(|s| s.name == "BankService").unwrap();
    assert_eq!(iface.kind, SymbolKind::Interface);

    let method = symbols.iter().find(|s| s.name == "Withdraw").unwrap();
    assert_eq!(method.kind, SymbolKind::Method);
    assert_eq!(method.parent.as_deref(), Some("Account"));

    let proc_fn = symbols.iter().find(|s| s.name == "ProcessTransfer").unwrap();
    assert_eq!(proc_fn.kind, SymbolKind::Function);
    assert!(proc_fn.calls.contains(&"Withdraw".to_string()));
    assert!(proc_fn.calls.contains(&"logAudit".to_string()));
    assert!(proc_fn.type_refs.contains(&"Account".to_string()));
}

#[test]
fn test_python_symbol_extraction() {
    let code = r#"
import os
from typing import Optional

class UserSession:
    def __init__(self, user_id: str):
        self.user_id = user_id

    def is_active(self) -> bool:
        return True

def authenticate_request(session: UserSession) -> bool:
    if session.is_active():
        track_metric()
        return True
    return False

def track_metric():
    print("metric tracked")
"#;

    let symbols = extract_symbols("auth.py", code);
    let sym_names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();

    assert!(sym_names.contains(&"UserSession"));
    assert!(sym_names.contains(&"__init__"));
    assert!(sym_names.contains(&"is_active"));
    assert!(sym_names.contains(&"authenticate_request"));
    assert!(sym_names.contains(&"track_metric"));

    let cls = symbols.iter().find(|s| s.name == "UserSession").unwrap();
    assert_eq!(cls.kind, SymbolKind::Class);

    let method = symbols.iter().find(|s| s.name == "is_active").unwrap();
    assert_eq!(method.kind, SymbolKind::Method);
    assert_eq!(method.parent.as_deref(), Some("UserSession"));

    let auth_fn = symbols.iter().find(|s| s.name == "authenticate_request").unwrap();
    assert_eq!(auth_fn.kind, SymbolKind::Function);
    assert!(auth_fn.calls.contains(&"is_active".to_string()));
    assert!(auth_fn.calls.contains(&"track_metric".to_string()));
    assert!(auth_fn.type_refs.contains(&"UserSession".to_string()));
}

#[test]
fn test_javascript_typescript_symbol_extraction() {
    let code = r#"
import { Config } from './config';

export interface TokenPayload {
    sub: string;
    exp: number;
}

export type AuthHeader = string;

export class AuthService {
    verify(token: string): boolean {
        return parseClaims(token) !== null;
    }
}

export function parseClaims(token: string): TokenPayload | null {
    validateToken(token);
    return null;
}

export const validateToken = (t: string) => {
    return t.length > 0;
};
"#;

    let symbols = extract_symbols("auth.ts", code);
    let sym_names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();

    assert!(sym_names.contains(&"TokenPayload"));
    assert!(sym_names.contains(&"AuthHeader"));
    assert!(sym_names.contains(&"AuthService"));
    assert!(sym_names.contains(&"verify"));
    assert!(sym_names.contains(&"parseClaims"));
    assert!(sym_names.contains(&"validateToken"));

    let iface = symbols.iter().find(|s| s.name == "TokenPayload").unwrap();
    assert_eq!(iface.kind, SymbolKind::Interface);
    assert_eq!(iface.language, Language::TypeScript);

    let verify_method = symbols.iter().find(|s| s.name == "verify").unwrap();
    assert_eq!(verify_method.kind, SymbolKind::Method);
    assert_eq!(verify_method.parent.as_deref(), Some("AuthService"));
    assert!(verify_method.calls.contains(&"parseClaims".to_string()));

    let parse_fn = symbols.iter().find(|s| s.name == "parseClaims").unwrap();
    assert_eq!(parse_fn.kind, SymbolKind::Function);
    assert!(parse_fn.calls.contains(&"validateToken".to_string()));
    assert!(parse_fn.type_refs.contains(&"TokenPayload".to_string()));
}
