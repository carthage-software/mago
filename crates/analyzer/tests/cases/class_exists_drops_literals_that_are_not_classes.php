<?php

declare(strict_types=1);

namespace ClassExistsLiterals;

final class Existing
{
    public function __construct(
        public int $value = 0,
    ) {}
}

interface Contract {}

enum Suit
{
    case Hearts;
}

function make_from_class_constant(bool $flag): object
{
    $name = $flag ? Existing::class : 'ClassExistsLiterals\\Missing';

    if (class_exists($name)) {
        return new $name();
    }

    return new Existing();
}

function make_from_plain_literals(bool $flag): object
{
    $name = $flag ? 'ClassExistsLiterals\\Existing' : 'ClassExistsLiterals\\Missing';

    if (class_exists($name)) {
        return new $name();
    }

    return new Existing();
}

/** @param class-string<Contract> $value */
function takes_contract_name(string $value): void
{
    echo $value;
}

/** @param class-string<Suit> $value */
function takes_suit_name(string $value): void
{
    echo $value;
}

function kinds(bool $flag): void
{
    $name = $flag ? 'ClassExistsLiterals\\Contract' : '\\ClassExistsLiterals\\Suit';

    if (interface_exists($name)) {
        takes_contract_name($name);
    }

    if (class_exists($name)) {
        takes_suit_name($name);
    }

    if (enum_exists($name)) {
        takes_suit_name($name);
    }
}
