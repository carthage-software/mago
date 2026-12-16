<?php

final class Foo
{
    public static function impure(): int
    {
        echo 'side effect';

        return 1;
    }

    /** @pure */
    public static function pure(): int
    {
        return 1;
    }
}

/** @param pure-callable $c */
function takes_pure(callable $c): void
{
    $c();
}

function test(): void
{
    // @mago-expect analysis:possibly-invalid-argument
    takes_pure([Foo::class, 'impure']);
    // @mago-expect analysis:possibly-invalid-argument
    takes_pure('Foo::impure');
    takes_pure([Foo::class, 'pure']);
    takes_pure('Foo::pure');
}
