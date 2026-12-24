<?php

declare(strict_types=1);

final class ForwardedNamedArguments
{
    public function __construct(
        public int $value = 0,
    ) {}

    public function collect(int ...$named): int
    {
        return count($named);
    }
}

/**
 * @throws ReflectionException
 * @throws Throwable
 */
function natives_forward_named_arguments(): void
{
    echo (new ReflectionClass(ForwardedNamedArguments::class))->newInstance(value: 1)->value;
    echo (int) (new ReflectionMethod(ForwardedNamedArguments::class, 'collect'))->invoke(
        new ForwardedNamedArguments(),
        x: 1,
    );
    echo (int) call_user_func([new ForwardedNamedArguments(), 'collect'], x: 1);

    $fiber = new Fiber(static function (int ...$named): void {
        echo count($named);
    });
    $fiber->start(x: 1);
}

function natives_reject_unknown_named_arguments(): void
{
    echo sprintf('%s', other: 'x'); // @mago-expect analysis:invalid-named-argument
}
