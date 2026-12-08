<?php

declare(strict_types=1);

function under_coalesce(bool $flag): mixed
{
    if ($flag) {
        $name = 'value';
    }

    // @mago-expect analysis:possibly-undefined-variable
    return ${$name}['key'] ?? 1;
}

function nested_in_isset(bool $flag): bool
{
    if ($flag) {
        $name = 'value';
    }

    // @mago-expect analysis:possibly-undefined-variable
    return isset(${${$name}});
}

function under_isset_offset(bool $flag): bool
{
    if ($flag) {
        $name = 'value';
    }

    // @mago-expect analysis:possibly-undefined-variable
    return isset(${$name}['key']);
}

function bare_isset(bool $flag): bool
{
    if ($flag) {
        $name = 'value';
    }

    return isset(${$name}) || isset($$name);
}

function bare_empty(bool $flag): bool
{
    if ($flag) {
        $name = 'value';
    }

    return empty(${$name});
}
