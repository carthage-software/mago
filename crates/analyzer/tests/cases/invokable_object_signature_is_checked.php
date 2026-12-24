<?php

declare(strict_types=1);

final class InvokableObjectSignatureIntToInt
{
    public function __invoke(int $value): int
    {
        return $value;
    }
}

final class InvokableObjectSignatureStringToInt
{
    public function __invoke(string $value): int
    {
        return strlen($value);
    }
}

final class InvokableObjectSignatureIntToString
{
    public function __invoke(int $value): string
    {
        return (string) $value;
    }
}

/**
 * @param callable(int): int $callback
 */
function invokable_object_signature_is_checked(callable $callback): int
{
    return $callback(1);
}

invokable_object_signature_is_checked(new InvokableObjectSignatureIntToInt());
// @mago-expect analysis:possibly-invalid-argument
invokable_object_signature_is_checked(new InvokableObjectSignatureStringToInt());
// @mago-expect analysis:possibly-invalid-argument
invokable_object_signature_is_checked(new InvokableObjectSignatureIntToString());
