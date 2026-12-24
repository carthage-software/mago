<?php

declare(strict_types=1);

function issue_3109_from_variable(): string
{
    $name = 'bzopen';
    if (!function_exists($name)) {
        return sprintf('Missing function %s.', $name);
    }

    return 'ok';
}

function issue_3109_from_array(): string
{
    $names = ['gzopen', 'bzopen'];
    if (!function_exists($names[1])) {
        return sprintf('Missing function %s.', $names[1]);
    }

    return 'ok';
}

/**
 * @param 'bzopen'|'gzopen' $name
 *
 * @return 'bzopen'|'gzopen'|null
 */
function issue_3109_from_union(string $name): ?string
{
    if (!function_exists($name)) {
        return $name;
    }

    return null;
}
