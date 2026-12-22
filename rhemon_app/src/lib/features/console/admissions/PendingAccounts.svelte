<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import CursorListView from '../CursorListView.svelte';
	import { normalizeUsernameQuery } from '../identities/api.ts';
	import PanelSection from '../PanelSection.svelte';
	import StateMark from '../StateMark.svelte';
	import { isUsernameFilter, type PendingAccount } from './api.ts';
	import type { PendingAdmissions } from './pending.svelte.ts';

	interface Props {
		pending: PendingAdmissions;
		onadmitted: (username: string) => void;
	}

	let { pending, onadmitted }: Props = $props();

	let usernameInput = $state('');
	let usernameError = $state<string>();
	let failure = $state<string | null>(null);
	let searchForm = $state<HTMLFormElement>();
	let heading = $state<HTMLHeadingElement>();

	onMount(() => void pending.reload());

	function search(event: SubmitEvent) {
		event.preventDefault();
		const wanted = normalizeUsernameQuery(usernameInput);
		usernameError = isUsernameFilter(wanted) ? undefined : m.console_admissions_filter_invalid();
		if (usernameError) {
			void focusFirstInvalidField(searchForm);
			return;
		}
		pending.showUsername(wanted);
	}

	async function admit(account: PendingAccount) {
		failure = null;
		const result = await pending.admit(account);
		if (result === null) return;
		if (result.ok) onadmitted(account.username);
		else failure = result.message;
		await tick();
		heading?.focus();
	}
</script>

<PanelSection
	title={m.console_admissions_pending_title()}
	description={m.console_admissions_pending_text()}
	bind:heading
>
	{#if pending.summaryFailure}
		<p class="note">{describeSettingsFailure(pending.summaryFailure)}</p>
	{:else if pending.summary}
		<p>
			{m.console_admissions_summary({
				admitted: pending.summary.admitted,
				waiting: pending.summary.waiting
			})}
		</p>
	{/if}
	{#if failure}
		<FormAlert title={m.console_admissions_admit_failed()} message={failure} />
	{/if}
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
	<CursorListView
		list={pending.list}
		label={m.console_admissions_pending_title()}
		failureTitle={m.console_admissions_pending_failed()}
		empty={pending.filtered
			? m.console_admissions_pending_none_filtered()
			: m.console_admissions_pending_none()}
	>
		{#snippet entry(account: PendingAccount)}
			<div class="entry">
				<div class="summary-line">
					<div class="name">
						<a href={resolve('/console/accounts/[username]', { username: account.username })}>
							{account.username}
						</a>
						<span class="display-name"><bdi>{account.displayName}</bdi></span>
						{#if account.restricted}
							<StateMark label={m.console_accounts_restricted()} emphasized />
						{/if}
					</div>
					<Button
						aria-label={m.console_admissions_admit_named({ username: account.username })}
						pending={pending.admitting === account.id}
						onclick={() => void admit(account)}
					>
						{m.console_admissions_admit()}
					</Button>
				</div>
				<dl>
					<div>
						<dt>{m.console_admissions_registered()}</dt>
						<dd>{formatRecordTime(account.registeredAt)}</dd>
					</div>
					{#if account.verifiedAt}
						<div>
							<dt>{m.console_admissions_confirmed()}</dt>
							<dd>{formatRecordTime(account.verifiedAt)}</dd>
						</div>
					{/if}
				</dl>
			</div>
		{/snippet}
	</CursorListView>
</PanelSection>

<style>
	form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-2);
	}

	form > :global(:first-child) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}

	.entry {
		display: grid;
		gap: var(--space-2);
	}

	.summary-line {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-4);
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0 var(--space-3);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	a {
		font-weight: var(--font-weight-medium);
	}

	.display-name,
	.note,
	dl {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		margin: 0;
	}

	dl > div {
		display: flex;
		gap: var(--space-1);
	}

	dt::after {
		content: ':';
	}

	dd {
		margin: 0;
	}
</style>
