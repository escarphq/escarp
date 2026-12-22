<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Identity } from '../identities/api.ts';
	import PanelSection from '../PanelSection.svelte';
	import AdmissionDetails from './AdmissionDetails.svelte';
	import { grantAdmission, loadAdmission, type Admission } from './api.ts';
	import { describeAdmissionFailure } from './failures.ts';
	import PublicInstanceHint from './PublicInstanceHint.svelte';
	import WithdrawAdmissionDialog from './WithdrawAdmissionDialog.svelte';

	interface Props {
		identity: Identity;
	}

	let { identity }: Props = $props();

	const USER_KIND = 'user';

	const session = getAccountSession();

	let admission = $state.raw<Admission | null | undefined>(undefined);
	let loadFailure = $state.raw<ApiFailure | null>(null);
	let failure = $state<string | null>(null);
	let granting = $state(false);
	let withdrawing = $state(false);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	const isOwnAccount = $derived(session.account?.id === identity.id);
	const eligible = $derived(identity.kind === USER_KIND && identity.verified);

	onMount(() => void load());

	async function load() {
		loadFailure = null;
		const result = await loadAdmission(identity.id);
		if (result.ok) admission = result.value;
		else loadFailure = result.failure;
	}

	async function grant() {
		if (granting) return;
		failure = null;
		announcement = null;
		granting = true;
		const result = await grantAdmission(identity.id);
		granting = false;
		if (!result.ok) {
			failure = describeAdmissionFailure(result.failure);
			await load();
			return;
		}
		admission = result.value;
		announcement = m.console_admissions_admitted_message({ username: identity.username });
		await tick();
		heading?.focus();
	}

	function closeWithdrawing() {
		withdrawing = false;
		void load();
	}

	async function finishWithdrawing() {
		withdrawing = false;
		announcement = m.console_admissions_withdrawn_message({ username: identity.username });
		await load();
		await tick();
		heading?.focus();
	}
</script>

<PanelSection
	title={m.console_admissions_account_title()}
	description={m.console_admissions_account_text()}
	bind:heading
>
	<PublicInstanceHint />
	<StatusMessage message={announcement} />
	{#if loadFailure}
		<LoadFailure
			title={m.console_admissions_account_failed()}
			message={describeAdmissionFailure(loadFailure)}
			onretry={() => void load()}
		/>
	{:else if admission === undefined}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{:else if admission}
		<p>{m.console_admissions_account_admitted()}</p>
		<AdmissionDetails {admission} />
		{#if !isOwnAccount}
			<div>
				<Button onclick={() => (withdrawing = true)}>{m.console_admissions_withdraw()}</Button>
			</div>
		{/if}
	{:else}
		<p>{m.console_admissions_account_not_admitted()}</p>
		{#if eligible}
			<div>
				<Button variant="primary" pending={granting} onclick={() => void grant()}>
					{m.console_admissions_admit()}
				</Button>
			</div>
		{:else}
			<p class="note">{m.console_admissions_not_eligible()}</p>
		{/if}
	{/if}
	{#if failure}
		<FormAlert title={m.console_admissions_admit_failed()} message={failure} />
	{/if}
</PanelSection>

{#if withdrawing}
	<WithdrawAdmissionDialog
		account={identity}
		onwithdrawn={() => void finishWithdrawing()}
		onclose={closeWithdrawing}
	/>
{/if}

<style>
	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
