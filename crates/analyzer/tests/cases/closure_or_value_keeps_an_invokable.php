<?php

declare(strict_types=1);

final class ClosureSiteUser
{
    public function __invoke(): string
    {
        return 'invoked';
    }

    public function greet(): string
    {
        return 'hi';
    }
}

/**
 * @template T
 * @param (\Closure(): T)|T $value
 * @return T
 *
 * @mago-expect analysis:mixed-return-statement
 */
function closure_site_value(mixed $value): mixed
{
    return $value instanceof \Closure ? $value() : $value;
}

/**
 * @template T
 * @param (callable(): T)|T $value
 * @return T
 */
function closure_site_callable(mixed $value): mixed
{
    return is_callable($value) ? $value() : $value;
}

/**
 * @template C of \Closure(): int
 * @param C $bound
 * @param callable(): int $callable
 */
function closure_site_calls(ClosureSiteUser $user, \Closure $bound, callable $callable): string
{
    \Mago\confirm(closure_site_value($user), 'ClosureSiteUser');
    \Mago\confirm(closure_site_value('time'), "string('time')");
    \Mago\confirm(closure_site_value([$user, 'greet']), "list{ClosureSiteUser, string('greet')}");
    \Mago\confirm(closure_site_value(static fn(): int => 1), 'int(1)');
    \Mago\confirm(closure_site_value($bound), 'int');
    \Mago\confirm(closure_site_value($callable), '(callable(): int)|int');
    \Mago\confirm(closure_site_callable($user), 'string');
    \Mago\confirm(closure_site_callable('time'), 'int');

    return closure_site_value($user)->greet();
}
