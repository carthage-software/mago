<?php

const enum = 1;

function enum(): void {}

class Enum
{
    public const A = 1;

    public static int $count = 0;

    public static function create(): static
    {
        return new static();
    }

    public function run(): void {}
}

enum Suit
{
    case Hearts;
}

enum From: int implements JsonSerializable
{
    case One = 1;

    public function jsonSerialize(): int
    {
        return $this->value;
    }
}

Enum::create();
enum::create();
Enum::create()->run();
Enum::A;
Enum::class;
Enum::$count = 2;
enum();
enum;

if (Enum::A === 1) Enum::create();

function run(): void
{
    Enum::create();

    goto enum;

    enum:
    Enum::create();
}
