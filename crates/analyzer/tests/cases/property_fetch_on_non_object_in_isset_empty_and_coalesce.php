<?php

declare(strict_types=1);

final class GuardedFetchUser
{
    public null|string $name = null;
    public string $title = '';
    public null|GuardedFetchUser $parent = null;
}

/** @param GuardedFetchUser|false $user */
function guarded_fetch_in_isset(GuardedFetchUser|bool $user): bool
{
    return isset($user->name);
}

/** @param GuardedFetchUser|false $user */
function guarded_fetch_in_coalesce(GuardedFetchUser|bool $user): null|string
{
    return $user->name ?? null;
}

/** @param GuardedFetchUser|false $user */
function guarded_fetch_in_empty(GuardedFetchUser|bool $user): bool
{
    return empty($user->name);
}

/** @param GuardedFetchUser|false $user */
function guarded_fetch_of_non_nullable_property(GuardedFetchUser|bool $user): string
{
    return $user->title ?? 'none';
}

function guarded_fetch_on_string(string $s): bool
{
    return isset($s->x);
}

/** @param GuardedFetchUser|false $user */
function unguarded_fetch(GuardedFetchUser|bool $user): null|string
{
    // @mago-expect analysis:invalid-property-access
    return $user->name;
}
