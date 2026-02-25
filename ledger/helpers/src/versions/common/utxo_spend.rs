// This file is part of midnight-node.
// Copyright (C) 2025 Midnight Foundation
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 (the "License");
// You may not use this file except in compliance with the License.
// You may obtain a copy of the License at
// http://www.apache.org/licenses/LICENSE-2.0
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use super::{
	DB, IntentHash, LedgerContext, SigningKey, UnshieldedTokenType, UtxoSpend, WalletSeed,
};
use std::sync::Arc;

pub struct UtxoSpendInfo<O> {
	pub value: u128,
	pub owner: O,
	pub token_type: UnshieldedTokenType,
	pub intent_hash: Option<IntentHash>,
	pub output_number: Option<u32>,
}

pub trait BuildUtxoSpend<D: DB + Clone>: Send + Sync {
	fn build(&self, context: Arc<LedgerContext<D>>) -> UtxoSpend;
	fn signing_key(&self, context: Arc<LedgerContext<D>>) -> SigningKey;
}

impl UtxoSpendInfo<WalletSeed> {
	/// Returns a vector of UtxoSpendInfo matching Utxos selected from the wallet to cover required_value
	/// of a token_type from the wallet specified by seed.
	pub fn min_match_utxos<D: DB + Clone>(
		context: Arc<LedgerContext<D>>,
		seed: WalletSeed,
		required_value: u128,
		token_type: UnshieldedTokenType,
	) -> (u128, Vec<UtxoSpendInfo<WalletSeed>>) {
		context.with_ledger_state(|ledger_state| {
			context.with_wallet_from_seed(seed, |wallet| {
				let owner = wallet.unshielded.signing_key().verifying_key();
				let matching_inputs = ledger_state
					.utxo
					.utxos
					.iter()
					.filter(|utxo| {
						utxo.0.type_ == token_type && utxo.0.owner == owner.clone().into()
					})
					.map(|utxo| UtxoSpendInfo {
						value: utxo.0.value,
						owner: seed,
						token_type: utxo.0.type_,
						intent_hash: Some(utxo.0.intent_hash),
						output_number: Some(utxo.0.output_no),
					})
					.collect();
				Self::select_inputs(matching_inputs, required_value).unwrap_or_else(|| {
					panic!(
						"Could not select UTXOs with {:?} of {:?} from {:?}",
						required_value, token_type, wallet
					)
				})
			})
		})
	}

	fn select_inputs<O>(
		mut inputs: Vec<UtxoSpendInfo<O>>,
		required: u128,
	) -> Option<(u128, Vec<UtxoSpendInfo<O>>)> {
		let mut total = 0u128;
		let mut selected = vec![];
		while !inputs.is_empty() {
			let idx = inputs
				.iter()
				.position(|qi| qi.value + total > required)
				.unwrap_or(inputs.len() - 1);
			let utxo = inputs.swap_remove(idx);
			total += utxo.value;
			selected.push(utxo);
			if total >= required {
				return Some((total, selected));
			}
		}
		None
	}
}

impl<D: DB + Clone> BuildUtxoSpend<D> for UtxoSpendInfo<WalletSeed> {
	fn build(&self, context: Arc<LedgerContext<D>>) -> UtxoSpend {
		context.with_wallet_from_seed(self.owner, |wallet| {
			let owner = wallet.unshielded.signing_key().verifying_key();

			UtxoSpend {
				value: self.value,
				owner,
				type_: self.token_type,
				intent_hash: self.intent_hash.expect(
					"BuildUtxoSpend::build should be called only with intent_hash specified",
				),
				output_no: self.output_number.expect(
					"BuildUtxoSpend::build should be called only with output_number specified",
				),
			}
		})
	}

	fn signing_key(&self, context: Arc<LedgerContext<D>>) -> SigningKey {
		context.with_wallet_from_seed(self.owner, |wallet| wallet.unshielded.signing_key().clone())
	}
}

// TODO: impl<D: DB + Clone> BuildUtxoSpend<D> for UtxoSpendInfo<VerifyingKey>
