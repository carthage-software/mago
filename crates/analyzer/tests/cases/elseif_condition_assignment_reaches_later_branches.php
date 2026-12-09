<?php

declare(strict_types=1);

function find_value(string $key): ?string
{
    return $key === '' ? null : $key;
}

function after_exiting_branches(string $key, bool $skip, bool $enabled): void
{
    if ($skip) {
        return;
    } elseif ($enabled && ($value = find_value($key)) === null) {
        return;
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $value;
}

function in_else(string $key, bool $skip, bool $enabled): void
{
    if ($skip) {
        return;
    } elseif ($enabled && ($value = find_value($key)) === null) {
        return;
    } else {
        // @mago-expect analysis:possibly-undefined-variable
        echo $value;
    }
}

function after_open_branch(string $key, bool $skip, bool $enabled): string
{
    if ($skip) {
        return '';
    } elseif ($enabled && ($value = find_value($key)) === null) {
        echo 'missing';
    }

    return $value ?? 'default';
}

function or_in_elseif(string $key, bool $skip): string
{
    if ($skip) {
        return '';
    } elseif ($key === '' || ($value = find_value($key)) === null) {
        return '';
    }

    return $value;
}
