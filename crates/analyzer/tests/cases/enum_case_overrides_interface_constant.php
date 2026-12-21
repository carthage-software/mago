<?php

declare(strict_types=1);

interface EnumCaseFinalConstant
{
    final public const FINAL = 1;
}

interface EnumCaseTypedConstant
{
    public const int TYPED = 1;
}

interface EnumCaseTypedConstantChild extends EnumCaseTypedConstant
{
}

enum EnumCaseUnitValue
{
    case Value;
}

interface EnumCaseUnitEnumConstant
{
    public const UnitEnum UNIT = EnumCaseUnitValue::Value;
}

enum EnumCaseOverridesFinal implements EnumCaseFinalConstant
{
    // @mago-expect analysis:override-final-constant
    case FINAL;
}

enum EnumCaseOverridesTyped implements EnumCaseTypedConstantChild
{
    // @mago-expect analysis:incompatible-constant-type
    case TYPED;
}

enum EnumCaseOverridesUnitEnum implements EnumCaseUnitEnumConstant
{
    case UNIT;
}
