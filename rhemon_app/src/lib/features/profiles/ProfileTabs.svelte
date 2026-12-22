<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import TabBar from '#lib/components/encyclopedia/TabBar.svelte';
	import { m } from '#lib/paraglide/messages.js';

	type ProfileSection = 'profile' | 'contributions';

	interface Props {
		username: string;
		active: ProfileSection;
	}

	let { username, active }: Props = $props();

	const sections = $derived([
		{
			id: 'profile',
			label: m.profile_tab_profile(),
			href: resolve('/@[username]', { username }),
			current: active === 'profile'
		},
		{
			id: 'contributions',
			label: m.changes_contributions_tab(),
			href: resolve('/@[username]/contributions', { username }),
			current: active === 'contributions'
		}
	] satisfies { id: ProfileSection; label: string; href: string; current: boolean }[]);
</script>

<TabBar label={m.profile_sections()} tabs={sections} />
