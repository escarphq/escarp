// SPDX-License-Identifier: AGPL-3.0-only

export const page = {
	data: {},
	error: null,
	form: null,
	params: {},
	route: { id: '/articles/[[language=content_language]]/[slug]' },
	state: {},
	status: 200,
	url: new URL('https://rhemon.example/articles/overhanging-shapes')
};

export const navigating = { from: null, to: null, type: null };

export const updated = { current: false, check: () => Promise.resolve(false) };
