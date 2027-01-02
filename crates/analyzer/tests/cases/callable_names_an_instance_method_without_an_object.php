<?php

declare(strict_types=1);

class CallableSubject
{
    public function instance(): string
    {
        return 'instance';
    }

    public static function shared(): string
    {
        return 'shared';
    }

    public function from_inside(): void
    {
        call_user_func('CallableSubject::instance');
        echo call_user_func([self::class, 'instance']);
        array_map([CallableSubject::class, 'instance'], [1]);
        usort_by(fn(): int => 1);

        $method = 'CallableSubject::instance';
        // @mago-expect analysis:invalid-static-method-access
        echo $method();
        // @mago-expect analysis:invalid-argument
        takes_a_callable([self::class, 'instance']);
    }

    public static function from_a_static_method(): void
    {
        // @mago-expect analysis:invalid-argument
        array_map([CallableSubject::class, 'instance'], [1]);
    }
}

final class CallableSubjectChild extends CallableSubject
{
    public function from_a_child(): void
    {
        array_map('CallableSubject::instance', [1]);
    }
}

final class CallableStranger
{
    public function from_another_class(): void
    {
        // @mago-expect analysis:invalid-argument
        array_map('CallableSubject::instance', [1]);
    }
}

function takes_a_callable(callable $callback): void
{
    $callback();
}

/** @param callable(): int $callback */
function usort_by(callable $callback): int
{
    return $callback();
}

function takes_a_handler(callable|array|string $handler): void
{
    if (is_callable($handler)) {
        $handler();
    }
}

/** @param class-string<CallableSubject> $class */
function calls(string $class, CallableSubject $subject, bool $flag): void
{
    $name = CallableSubject::class . '::instance';
    // @mago-expect analysis:invalid-static-method-access
    echo $name();

    $pair = [CallableSubject::class, 'instance'];
    // @mago-expect analysis:invalid-static-method-access
    echo $pair();

    $of_class = [$class, 'instance'];
    // @mago-expect analysis:invalid-static-method-access
    echo $of_class();

    $shared_name = CallableSubject::class . '::shared';
    echo $shared_name();

    $shared_pair = [$class, 'shared'];
    echo $shared_pair();

    $with_object = [$subject, 'instance'];
    echo $with_object();

    // @mago-expect analysis:invalid-argument
    takes_a_callable('CallableSubject::instance');
    // @mago-expect analysis:invalid-argument
    takes_a_callable([$class, 'instance']);
    // @mago-expect analysis:possibly-invalid-argument
    takes_a_callable($flag ? [$subject, 'instance'] : [$class, 'instance']);
    // @mago-expect analysis:invalid-argument
    call_user_func([CallableSubject::class, 'instance']);

    takes_a_callable('CallableSubject::shared');
    takes_a_callable([$class, 'shared']);
    takes_a_callable([$subject, 'instance']);
    takes_a_callable($subject->instance(...));
    takes_a_handler([CallableSubject::class, 'instance']);
}
