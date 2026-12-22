<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import BotLabel from '#lib/features/badges/BotLabel.svelte';
	import type { IdentityKind } from './identity-kind.ts';

	interface Props {
		username: string;
		kind?: IdentityKind;
	}

	let { username, kind = 'user' }: Props = $props();
</script>

<a href={resolve('/@[username]', { username })}>{username}</a>{#if kind === 'bot'}&nbsp;<BotLabel
	/>{/if}

<style>
	a {
		color: inherit;
		overflow-wrap: anywhere;
	}

	a:hover {
		color: var(--color-accent);
	}
</style>
