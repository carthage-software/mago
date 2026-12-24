<?php

declare(strict_types=1);

function find_value(string $key): ?string
{
    return $key === '' ? null : $key;
}

function after_and(string $key, bool $enabled): void
{
    if ($enabled && ($value = find_value($key)) === null) {
        return;
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $value;
}

function after_truthy_and(string $key, bool $enabled): void
{
    if ($enabled && ($value = find_value($key))) {
        return;
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo (string) $value;
}

function after_or(?string $key): string
{
    if ($key === null || ($value = find_value($key)) === null) {
        return '';
    }

    return $value;
}
