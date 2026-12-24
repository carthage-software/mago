<?php

namespace Snmp;

#[\Mago\AvailableSince(80600)]
enum Mib
{
    case AllowUnderscores;
    case CommentTerm;
    case Replace;
}

#[\Mago\AvailableSince(80600)]
enum OidOutput
{
    case Suffix;
    case Module;
    case Full;
    case Numeric;
    case Ucd;
    case None;
}

#[\Mago\AvailableSince(80600)]
enum Output
{
    case NumericIndex;
    case EnumPrint;
    case EscapeQuotes;
    case QuickPrint;
    case NumericTimeticks;
    case HexText;
    case DontPrintUnits;
    case ExtendedIndex;
}

#[\Mago\AvailableSince(80600)]
enum StringOutput
{
    case Guess;
    case Ascii;
    case Hex;
}
