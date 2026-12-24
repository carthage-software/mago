<?php

declare(strict_types=1);

const NO = false;
final class Flag { public const OFF = false; }

// @mago-expect analysis:false-operand
function a(?string $s): string { if (is_null($s) == false) { return $s; } return ''; }
// @mago-expect analysis:false-operand
function b(?string $s): string { return ($s === null) == false ? $s : ''; }
// @mago-expect analysis:false-operand
function c(?string $s): string { if (is_string($s) == NO) { return ''; } return $s; }
// @mago-expect analysis:false-operand
function d(?string $s): string { if (is_string($s) != Flag::OFF) { return $s; } return ''; }
// @mago-expect analysis:false-operand
function e(?string $s): string { return ($s === null) == Flag::OFF ? $s : ''; }
