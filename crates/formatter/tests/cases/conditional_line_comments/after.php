<?php

$index = $use_primary
    ? DB_PRIMARY // use latest values
    : DB_REPLICA; // replica is fine here

$title = $is_new // decides the wording
    ? 'Create' // shown on the first visit
    : 'Edit'; // shown afterwards

$parent = isset($_SERVER['HTTP_HOST'])
    ? rawurlencode($_SERVER['HTTP_HOST']) // phpcs:ignore WordPress.Security.ValidatedSanitizedInput
    : '';

$value = $token // @phan-suppress-next-line PhanTypeMismatchArgument
    ? $this->client->get($key, $token)
    : $this->client->get($key);

$cache->purge(
    $url,
    $manual
        ? Cache::PRESEND // just a manual purge
        : Cache::POSTSEND,
);

$options = [
    'age' => $deceased
        ? get_age($birth, $death) // wants YYYYMMDD
        : get_age($birth),
    'name' => $name,
];

$order = match ($name) {
    'core/main' => 2,
    default => str_starts_with($name, 'core/l10n/')
        ? 1 // directly after core/main
        : 0, // keep the current order
};

$filter = fn(array $row): array => count($row) < $columns // too short
    ? array_pad($row, $columns, null)
    : $row;

$nested = $a
    ? $b + 1 // from a
    : (
        $c
            ? 3 // from c
            : 4
    );

$negated = !(
    $a // first
        ? $b
        : $c
);

$short = $a /* first */ ? $b /* second */ : $c; // third

function compare($a, $b)
{
    return $a->priority !== $b->priority
        ? $a->priority - $b->priority // different type, order by type
        : strcmp($a->name, $b->name); // same type, order by name
}
