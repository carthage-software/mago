<?php

declare(strict_types=1);

final class Foo
{
    /** @return array<string, int> */
    public function get(string $k): array
    {
        return [$k => 1];
    }
}

final class R
{
    public null|int $p = null;

    public static null|int $s = null;

    public const array P = ['k' => 1];
}

function method_receiver_in_coalesce(bool $b): int
{
    if ($b) {
        $o = new Foo();
    }

    // @mago-expect analysis:possibly-undefined-variable
    return $o->get('k')['x'] ?? 0;
}

function method_receiver_in_isset(bool $b): bool
{
    if ($b) {
        $o = new Foo();
    }

    // @mago-expect analysis:possibly-undefined-variable
    return isset($o->get('k')['x']);
}

function dynamic_property_name(R $r): bool
{
    if (rand(0, 1)) {
        $n = 'p';
    }

    // @mago-expect analysis:possibly-undefined-variable
    return isset($r->{$n});
}

function dynamic_static_property_name(): bool
{
    if (rand(0, 1)) {
        $s = 's';
    }

    // @mago-expect analysis:possibly-undefined-variable
    return isset(R::${$s});
}

function property_receiver_stays_quiet(bool $b): bool
{
    if ($b) {
        $r = new R();
    }

    return isset($r->p);
}
