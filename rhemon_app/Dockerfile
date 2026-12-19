# syntax=docker/dockerfile:1

FROM node:24-alpine AS build
WORKDIR /src
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN npm install --global "$(node --print "require('./package.json').packageManager")"
COPY rhemon_app/package.json rhemon_app/
RUN --mount=type=cache,target=/root/.cache/pnpm \
    pnpm install --frozen-lockfile --store-dir /root/.cache/pnpm
COPY rhemon_app rhemon_app
RUN pnpm --filter @rhemon/app build

FROM node:24-alpine
WORKDIR /app
COPY --from=build /src/rhemon_app/package.json package.json
COPY --from=build /src/rhemon_app/build build
USER node
ENV NODE_ENV=production \
    HOST=0.0.0.0 \
    PORT=3000
EXPOSE 3000
CMD ["node", "build"]
