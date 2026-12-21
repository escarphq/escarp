<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		IDENTITY_SEARCH_LIMIT,
		normalizeUsernameQuery,
		searchIdentities,
		type Identity
	} from './api.ts';
	import IdentityMarks from './IdentityMarks.svelte';

	let form = $state<HTMLFormElement>();
	let input = $state('');
	let inputError = $state<string>();
	let searching = $state(false);
	let failure = $state<string | null>(null);
	let found = $state.raw<Identity[] | null>(null);

	async function search(event: SubmitEvent) {
		event.preventDefault();
		if (searching) return;
		const username = normalizeUsernameQuery(input);
		inputError = username === '' ? m.console_accounts_search_missing() : undefined;
		if (inputError) {
			await focusFirstInvalidField(form);
			return;
		}
		searching = true;
		failure = null;
		const result = await searchIdentities(username);
		searching = false;
		found = result.ok ? result.value : null;
		if (!result.ok) failure = describeSettingsFailure(result.failure);
	}

	function describeCount(count: number): string {
		if (count === 0) return m.console_accounts_search_none();
		return count >= IDENTITY_SEARCH_LIMIT
			? m.console_accounts_search_limited({ count })
			: m.console_accounts_search_found({ count });
	}
</script>

<div class="identity-search">
	<form bind:this={form} role="search" novalidate onsubmit={search}>
		<div class="query">
			<TextField
				label={m.console_accounts_search_label()}
				bind:value={input}
				hint={m.console_accounts_search_hint()}
				error={inputError}
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
			/>
		</div>
		<Button type="submit" pending={searching}>{m.console_accounts_search_submit()}</Button>
	</form>
	{#if failure}
		<FormAlert title={m.console_accounts_search_failed()} message={failure} />
	{/if}
	<p class="count" role="status">{found ? describeCount(found.length) : ''}</p>
	{#if found && found.length > 0}
		<ul class="results" aria-label={m.console_accounts_search_results()}>
			{#each found as identity (identity.id)}
				<li>
					<div class="name">
						<a href={resolve('/console/accounts/[username]', { username: identity.username })}>
							{identity.username}
						</a>
						<span class="display-name"><bdi>{identity.displayName}</bdi></span>
					</div>
					<IdentityMarks {identity} />
				</li>
			{/each}
		</ul>
	{/if}
</div>

<style>
	.identity-search {
		display: grid;
		gap: var(--space-3);
	}

	.identity-search > * {
		min-inline-size: 0;
	}

	form {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		gap: var(--space-3);
		align-items: start;
		max-inline-size: var(--size-settings-content);
	}

	form > :global(button) {
		margin-block-start: calc(1lh + var(--space-1));
	}

	.count {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.count:empty {
		position: absolute;
	}

	.results {
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	.results > li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-4);
		padding-block: var(--space-3);
	}

	.results > li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-3);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	a {
		font-weight: var(--font-weight-medium);
	}

	.display-name {
		color: var(--color-text-muted);
	}

	@media (width < 30rem) {
		form {
			grid-template-columns: minmax(0, 1fr);
		}

		form > :global(button) {
			justify-self: start;
			margin-block-start: 0;
		}
	}
</style>
