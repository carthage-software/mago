<?php

declare(strict_types=1);

final class StaticMethodCallableUser {}

/**
 * @template E of object
 */
abstract class StaticMethodCallableBase
{
    /**
     * @return list<E>
     */
    public static function all(): array
    {
        return [];
    }
}

/**
 * @param StaticMethodCallableBase<StaticMethodCallableUser> $base
 *
 * @return (Closure(): list<StaticMethodCallableUser>)
 */
function static_method_callable(StaticMethodCallableBase $base): Closure
{
    return $base::all(...);
}

/**
 * @param StaticMethodCallableBase<StaticMethodCallableUser> $base
 *
 * @return (Closure(): list<StaticMethodCallableUser>)
 */
function static_method_callable_through_arrow(StaticMethodCallableBase $base): Closure
{
    return $base->all(...);
}
