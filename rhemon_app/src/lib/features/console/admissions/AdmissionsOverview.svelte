<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import { normalizeUsernameQuery, type IdentityReference } from '../identities/api.ts';
	import PanelSection from '../PanelSection.svelte';
	import AdmissionDetails from './AdmissionDetails.svelte';
	import AdmitAccountForm from './AdmitAccountForm.svelte';
	import {
		ADMISSION_SOURCES,
		isUsernameFilter,
		loadAdmissions,
		type Admission,
		type AdmissionSource
	} from './api.ts';
	import { describeAdmissionSource } from './labels.ts';
	import PendingAccounts from './PendingAccounts.svelte';
	import { PendingAdmissions } from './pending.svelte.ts';
	import PublicInstanceHint from './PublicInstanceHint.svelte';
	import WithdrawAdmissionDialog from './WithdrawAdmissionDialog.svelte';

	const ANY = '';

	const session = getAccountSession();

	let usernameInput = $state('');
	let username = $state('');
	let usernameError = $state<string>();
	let source = $state<AdmissionSource | typeof ANY>(ANY);
	let withdrawing = $state.raw<IdentityReference | null>(null);
	let announcement = $state<string | null>(null);
	let searchForm = $state<HTMLFormElement>();
	let heading = $state<HTMLHeadingElement>();

	const list = new CursorList<Admission>((cursor) =>
		loadAdmissions({ username, source: source || null }, cursor)
	);
	const pending = new PendingAdmissions();
	const filtered = $derived(username !== '' || source !== ANY);

	onMount(() => void list.reload());

	function showFiltered() {
		list.clear();
		void list.reload();
	}

	function search(event: SubmitEvent) {
		event.preventDefault();
		const wanted = normalizeUsernameQuery(usernameInput);
		usernameError = isUsernameFilter(wanted) ? undefined : m.console_admissions_filter_invalid();
		if (usernameError) {
			void focusFirstInvalidField(searchForm);
			return;
		}
		username = wanted;
		showFiltered();
	}

	function finishAdmitting(admitted: string) {
		announcement = m.console_admissions_admitted_message({ username: admitted });
		void list.reload();
		void pending.reload();
	}

	function finishAdmittingPending(admitted: string) {
		announcement = m.console_admissions_admitted_message({ username: admitted });
		void list.reload();
	}

	async function finishWithdrawing(account: IdentityReference) {
		withdrawing = null;
		announcement = m.console_admissions_withdrawn_message({ username: account.username });
		await tick();
		heading?.focus();
		await Promise.all([list.reload(), pending.reload()]);
	}
</script>

<ConsolePanel
	title={m.console_admissions_title()}
	description={m.console_admissions_description()}
	bind:heading
>
	<PublicInstanceHint />
	<StatusMessage message={announcement} />
	<PanelSection title={m.console_admissions_admit()}>
		<AdmitAccountForm onadmitted={finishAdmitting} />
	</PanelSection>
	<PendingAccounts {pending} onadmitted={finishAdmittingPending} />
	<PanelSection title={m.console_admissions_list_title()}>
		<div class="filters">
			<form bind:this={searchForm} novalidate role="search" onsubmit={search}>
				<TextField
					type="search"
					label={m.console_admissions_filter_username()}
					autocomplete="off"
					spellcheck="false"
					bind:value={usernameInput}
					error={usernameError}
				/>
				<div>
					<Button type="submit">{m.console_admissions_filter_apply()}</Button>
				</div>
			</form>
			<SelectField
				label={m.console_admissions_source()}
				options={[
					{ value: ANY, label: m.console_filter_any() },
					...ADMISSION_SOURCES.map((value) => ({ value, label: describeAdmissionSource(value) }))
				]}
				bind:value={source}
				onchange={showFiltered}
			/>
		</div>
		<CursorListView
			{list}
			label={m.console_admissions_list_title()}
			failureTitle={m.console_admissions_load_failed()}
			empty={filtered ? m.console_admissions_none_filtered() : m.console_admissions_none()}
		>
			{#snippet entry(admission: Admission)}
				<div class="entry">
					<div class="summary">
						<a
							href={resolve('/console/accounts/[username]', {
								username: admission.account.username
							})}
						>
							{admission.account.username}
						</a>
						{#if admission.account.id !== session.account?.id}
							<Button onclick={() => (withdrawing = admission.account)}>
								{m.console_admissions_withdraw()}
							</Button>
						{/if}
					</div>
					<AdmissionDetails {admission} />
				</div>
			{/snippet}
		</CursorListView>
	</PanelSection>
</ConsolePanel>

{#if withdrawing}
	{@const account = withdrawing}
	<WithdrawAdmissionDialog
		{account}
		onwithdrawn={() => void finishWithdrawing(account)}
		onclose={() => {
			withdrawing = null;
			void list.reload();
		}}
	/>
{/if}

<style>
	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3) var(--space-4);
	}

	.filters form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-2);
	}

	.filters > :global(*),
	.filters form > :global(:first-child) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}

	.entry {
		display: grid;
		gap: var(--space-2);
	}

	.summary {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-4);
		overflow-wrap: anywhere;
	}

	a {
		font-weight: var(--font-weight-medium);
	}
</style>
