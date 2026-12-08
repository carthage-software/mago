<?php

declare(strict_types=1);

/** @deprecated */
function old_function(): void
{
}

final class Legacy
{
    /** @deprecated */
    public function old(): void
    {
    }

    /** @deprecated */
    public static function oldStatic(): void
    {
    }

    public function current(): void
    {
    }
}

/** @return list<Closure> */
function references(): array
{
    // @mago-expect analysis:deprecated-function
    $function = old_function(...);
    // @mago-expect analysis:deprecated-method
    $method = (new Legacy())->old(...);
    // @mago-expect analysis:deprecated-method
    $static = Legacy::oldStatic(...);
    $current = (new Legacy())->current(...);

    return [$function, $method, $static, $current];
}

/** @deprecated */
function also_deprecated(): Closure
{
    return old_function(...);
}
