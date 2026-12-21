<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { tooltip } from '../ui/tooltip.ts';

	const account = getAccountSession();

	const name = $derived(account.account?.displayName || account.account?.username || '');
</script>

{#if account.status === 'signed-in' && account.account}
	<span
		class="avatar"
		role="img"
		aria-label={m.studio_account_signed_in_as({ name })}
		{@attach tooltip(name)}
	>
		<DefaultAvatar color={account.account.defaultAvatarColor} size="fill" />
	</span>
{:else if account.status === 'signed-out'}
	<a class="sign-in" href={resolve('/login')} target="_blank">{m.studio_action_sign_in()}</a>
{:else}
	<span class="avatar placeholder" aria-hidden="true"></span>
{/if}

<style>
	.avatar {
		display: inline-grid;
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		border-radius: var(--radius-full);
	}

	.placeholder {
		background-color: var(--studio-raised);
	}

	.sign-in {
		padding-inline: var(--studio-gap-3);
		color: var(--studio-text-muted);
		text-decoration: none;
	}

	.sign-in:hover {
		color: var(--studio-text);
	}
</style>
