<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { describeLanguage } from '../drafts/languages.ts';
	import type { PublishedAddress } from '../session/published-address.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import ChangeAddressDialog from './ChangeAddressDialog.svelte';
	import ChangeLanguageDialog from './ChangeLanguageDialog.svelte';

	interface Props {
		address: PublishedAddress;
	}

	let { address }: Props = $props();

	let changing = $state<'language' | 'address' | undefined>();

	function close() {
		changing = undefined;
	}
</script>

<FieldRow label="Language">
	<div class="value">
		<span>{describeLanguage(address.language)}</span>
		<ActionButton aria-label="Change language…" onclick={() => (changing = 'language')}>
			Change…
		</ActionButton>
	</div>
</FieldRow>
<FieldRow label="Address">
	<div class="value">
		<span>{resolveArticlePath(address)}</span>
		{#if address.hasLanguage}
			<ActionButton aria-label="Change address…" onclick={() => (changing = 'address')}>
				Change…
			</ActionButton>
		{/if}
	</div>
</FieldRow>
{#if !address.hasLanguage}
	<p class="note">Set the language of the article first to change its address.</p>
{/if}

{#if changing === 'language'}
	<ChangeLanguageDialog {address} onclose={close} />
{:else if changing === 'address'}
	<ChangeAddressDialog {address} onclose={close} />
{/if}

<style>
	.value {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-3);
	}

	span {
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
