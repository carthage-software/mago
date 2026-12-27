<?php

/** @param array<string, bool> $fields */
function a(array $fields): array
{
    $payload = [];
    $extensions = [];
    foreach ($fields as $name => $ext) {
        $cursor = &$payload;
        if ($ext) {
            $cursor = &$extensions;
        }
        $cursor[$name] = 1;
    }
    if ($payload === []) {
        return [];
    }
    if ($extensions !== []) {
        $payload['extensions'] = $extensions;
    }
    return $payload;
}

function b(): void
{
    $a = 1;
    $other = 'other';
    $b = &$a;
    $c = &$b;
    $b = &$other;
    $a = 2;
    \Mago\confirm($c, 'int(2)');
    $b = 'written';
    \Mago\confirm($other, "string('written')");
    \Mago\confirm($a, 'int(2)');
}

/** @param array<int, string> $s */
function c(array $s): void
{
    $a = 1;
    $b = &$a;
    foreach ($s as $b) {
    }
    if ($a === 'x') {
        echo 1;
    }
}

function d(): void
{
    $a = 1;
    $b = &$a;
    $b = 'x';
    \Mago\confirm($a, "string('x')");
    $a = 2;
    \Mago\confirm($b, 'int(2)');
}

function e(bool $c): void
{
    $a = 1;
    $z = 5;
    $b = &$z;
    if ($c) {
        $b = &$a;
    }
    $b = 'x';
    \Mago\confirm($a, "int(1)|string('x')");
    \Mago\confirm($z, "int(5)|string('x')");
    \Mago\confirm($b, "string('x')");
}

function f(): void
{
    $a = 1;
    $b = &$a;
    unset($b);
    $b = 'x';
    \Mago\confirm($a, 'int(1)');
}

function g(bool $c): void
{
    $a = 1;
    $b = &$a;
    if ($c) {
        unset($b);
    }
    $b = 'x';
    \Mago\confirm($a, "int(1)|string('x')");
}

function h(): void
{
    $a = 1;
    $b = &$a;
    $b++;
    \Mago\confirm($a, 'int(2)');
    $b .= 'q';
    \Mago\confirm($a, "string('2q')");
}

function i(string $s): void
{
    $m = [];
    $n = &$m;
    preg_match('/a/', $s, $n);
    if ($m === []) {
        echo 1;
    }
}

function j(): void
{
    $a = [];
    $b = &$a;
    $b[] = 1;
    \Mago\confirm($a, 'non-empty-list<int(1)>');
}

function k(): void
{
    $a = [1];
    $b = &$a;
    [$b, $q] = [2, 3];
    \Mago\confirm($a, 'int(2)');
    echo $q;
}

function l(bool $c): void
{
    $a = 1;
    $z = 5;
    $b = &$z;
    try {
        $b = &$a;
        may();
    } catch (Exception) {
    }
    $b = 'x';
    if ($a === 'x') {
        echo 1;
    }
    if ($z === 'x') {
        echo 1;
    }
}

/** @throws Exception */
function may(): void
{
    if (rand() > 1) {
        throw new Exception();
    }
}

function m(int $c): void
{
    $a = 1;
    $z = 5;
    $b = &$z;
    switch ($c) {
        case 1:
            $b = &$a;
            break;
        default:
            break;
    }
    $b = 'x';
    if ($a === 'x') {
        echo 1;
    }
    if ($z === 'x') {
        echo 1;
    }
}

function n(int $c): void
{
    $a = 1;
    $b = &$a;
    while ($c-- > 0) {
        $b = $b . 'x';
    }
    if ($a === 1) {
        echo 1;
    } else {
        echo $a;
    }
}

function o(int|string|null $v): void
{
    $b = &$v;
    if ($b === null) {
        $b = 1;
    }
    if ($v === null) {
        echo 1;
    }
}

/** @param array{x: int} $q */
function p(array $q): void
{
    $b = &$q;
    $b['x'] = 'k';
    \Mago\confirm($q['x'], "string('k')");
}

function q(bool $c): void
{
    $a = 1;
    $z = 5;
    if ($c) {
        $b = &$a;
    } else {
        $b = &$z;
    }
    /** @mago-expect analysis:reference-reused-from-confusing-scope */
    $b = 'x';
    if ($a === 'x') {
        echo 1;
    }
    if ($z === 'x') {
        echo 1;
    }
    if ($a === 1) {
        echo 1;
    }
}

function r(bool $c): void
{
    $a = 1;
    $z = 5;
    $b = &$z;
    if ($c) {
        $b = &$a;
    }
    if ($b === 1) {
        \Mago\confirm($z, 'int(5)');
    }
}

function s(): void
{
    $a = 1;
    $b = &$a;
    $c = &$b;
    unset($b);
    $a = 'x';
    \Mago\confirm($c, "string('x')");
}

/**
 * @param list<string> $keys
 *
 * @mago-ignore analysis:mixed-array-access,mixed-assignment
 */
function t(array $keys, mixed $value): void
{
    $a = ['x' => $value];
    $b = &$a;
    foreach ($keys as $key) {
        $b = &$b[$key];
    }

    /** @mago-expect analysis:mixed-array-assignment */
    $b['last'] = 1;
    \Mago\confirm($a, 'array<array-key, mixed>');
}

/** @param array<string, int> $values */
function u(string $path, array $values): void
{
    $a = $values;
    $b = &$a;
    foreach (explode('.', $path) as $key) {
        $b = &$b[$key];
    }

    $b = 'x';
    \Mago\confirm($a, 'array<string, int>');
}
