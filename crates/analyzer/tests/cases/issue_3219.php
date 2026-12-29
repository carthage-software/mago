<?php

declare(strict_types=1);

const ISSUE_3219_OFF = false;
const ISSUE_3219_ON = true;

final class Issue3219
{
    public const int RETRIES = 0;

    public static bool $running = false;

    public function foo(): void {}
}

/** @param 1 $_i */
function issue_3219_take(int $_i): void {}

function issue_3219_logical(): void
{
    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
        // @mago-expect analysis:redundant-logical-operation
    } while ((false || true) && false);
}

function issue_3219_arithmetic(): void
{
    $a = new Issue3219();
    $i = 0;
    do {
        $a->foo();
        $a = null;
        $i++;
        issue_3219_take($i);
    } while ((2 * 2) - 4);
}

function issue_3219_falsy_values(): void
{
    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while (null);

    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while (0.0);

    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while ('0');

    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while ('');

    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while ([]);

    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while (!true);
}

function issue_3219_constants(): void
{
    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
    } while (ISSUE_3219_OFF);

    $a = new Issue3219();
    do {
        $a->foo();
        $a = null;
        // @mago-expect analysis:impossible-condition
    } while (Issue3219::RETRIES);
}

function issue_3219_true_constant_loops(): void
{
    $a = new Issue3219();
    do {
        // @mago-expect analysis:possible-method-access-on-null
        $a->foo();
        $a = null;
    } while (ISSUE_3219_ON);
}

function issue_3219_variable_loops(): void
{
    $a = new Issue3219();
    $again = false;
    do {
        // @mago-expect analysis:possible-method-access-on-null
        $a->foo();
        $a = null;
        $again = !$again;
    } while ($again);
}

function issue_3219_static_property_loops(): void
{
    $a = new Issue3219();
    Issue3219::$running = false;
    do {
        // @mago-expect analysis:possible-method-access-on-null
        $a->foo();
        $a = null;
        Issue3219::$running = (bool) rand(0, 1);
    } while (Issue3219::$running);
}
