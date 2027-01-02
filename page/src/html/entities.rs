const NAMES: &str = "\
    AElig \u{c6}\nAElig; \u{c6}\nAMP &\nAMP; &\nAacute \u{c1}\nAacute; \u{c1}\nAbreve; \u{102}\n\
    Acirc \u{c2}\nAcirc; \u{c2}\nAcy; \u{410}\nAfr; \u{1d504}\nAgrave \u{c0}\nAgrave; \u{c0}\n\
    Alpha; \u{391}\nAmacr; \u{100}\nAnd; \u{2a53}\nAogon; \u{104}\nAopf; \u{1d538}\n\
    ApplyFunction; \u{2061}\nAring \u{c5}\nAring; \u{c5}\nAscr; \u{1d49c}\nAssign; \u{2254}\n\
    Atilde \u{c3}\nAtilde; \u{c3}\nAuml \u{c4}\nAuml; \u{c4}\nBackslash; \u{2216}\nBarv; \u{2ae7}\n\
    Barwed; \u{2306}\nBcy; \u{411}\nBecause; \u{2235}\nBernoullis; \u{212c}\nBeta; \u{392}\n\
    Bfr; \u{1d505}\nBopf; \u{1d539}\nBreve; \u{2d8}\nBscr; \u{212c}\nBumpeq; \u{224e}\n\
    CHcy; \u{427}\nCOPY \u{a9}\nCOPY; \u{a9}\nCacute; \u{106}\nCap; \u{22d2}\n\
    CapitalDifferentialD; \u{2145}\nCayleys; \u{212d}\nCcaron; \u{10c}\nCcedil \u{c7}\n\
    Ccedil; \u{c7}\nCcirc; \u{108}\nCconint; \u{2230}\nCdot; \u{10a}\nCedilla; \u{b8}\n\
    CenterDot; \u{b7}\nCfr; \u{212d}\nChi; \u{3a7}\nCircleDot; \u{2299}\nCircleMinus; \u{2296}\n\
    CirclePlus; \u{2295}\nCircleTimes; \u{2297}\nClockwiseContourIntegral; \u{2232}\n\
    CloseCurlyDoubleQuote; \u{201d}\nCloseCurlyQuote; \u{2019}\nColon; \u{2237}\nColone; \u{2a74}\n\
    Congruent; \u{2261}\nConint; \u{222f}\nContourIntegral; \u{222e}\nCopf; \u{2102}\n\
    Coproduct; \u{2210}\nCounterClockwiseContourIntegral; \u{2233}\nCross; \u{2a2f}\n\
    Cscr; \u{1d49e}\nCup; \u{22d3}\nCupCap; \u{224d}\nDD; \u{2145}\nDDotrahd; \u{2911}\n\
    DJcy; \u{402}\nDScy; \u{405}\nDZcy; \u{40f}\nDagger; \u{2021}\nDarr; \u{21a1}\nDashv; \u{2ae4}\n\
    Dcaron; \u{10e}\nDcy; \u{414}\nDel; \u{2207}\nDelta; \u{394}\nDfr; \u{1d507}\n\
    DiacriticalAcute; \u{b4}\nDiacriticalDot; \u{2d9}\nDiacriticalDoubleAcute; \u{2dd}\n\
    DiacriticalGrave; `\nDiacriticalTilde; \u{2dc}\nDiamond; \u{22c4}\nDifferentialD; \u{2146}\n\
    Dopf; \u{1d53b}\nDot; \u{a8}\nDotDot; \u{20dc}\nDotEqual; \u{2250}\n\
    DoubleContourIntegral; \u{222f}\nDoubleDot; \u{a8}\nDoubleDownArrow; \u{21d3}\n\
    DoubleLeftArrow; \u{21d0}\nDoubleLeftRightArrow; \u{21d4}\nDoubleLeftTee; \u{2ae4}\n\
    DoubleLongLeftArrow; \u{27f8}\nDoubleLongLeftRightArrow; \u{27fa}\n\
    DoubleLongRightArrow; \u{27f9}\nDoubleRightArrow; \u{21d2}\nDoubleRightTee; \u{22a8}\n\
    DoubleUpArrow; \u{21d1}\nDoubleUpDownArrow; \u{21d5}\nDoubleVerticalBar; \u{2225}\n\
    DownArrow; \u{2193}\nDownArrowBar; \u{2913}\nDownArrowUpArrow; \u{21f5}\nDownBreve; \u{311}\n\
    DownLeftRightVector; \u{2950}\nDownLeftTeeVector; \u{295e}\nDownLeftVector; \u{21bd}\n\
    DownLeftVectorBar; \u{2956}\nDownRightTeeVector; \u{295f}\nDownRightVector; \u{21c1}\n\
    DownRightVectorBar; \u{2957}\nDownTee; \u{22a4}\nDownTeeArrow; \u{21a7}\nDownarrow; \u{21d3}\n\
    Dscr; \u{1d49f}\nDstrok; \u{110}\nENG; \u{14a}\nETH \u{d0}\nETH; \u{d0}\nEacute \u{c9}\n\
    Eacute; \u{c9}\nEcaron; \u{11a}\nEcirc \u{ca}\nEcirc; \u{ca}\nEcy; \u{42d}\nEdot; \u{116}\n\
    Efr; \u{1d508}\nEgrave \u{c8}\nEgrave; \u{c8}\nElement; \u{2208}\nEmacr; \u{112}\n\
    EmptySmallSquare; \u{25fb}\nEmptyVerySmallSquare; \u{25ab}\nEogon; \u{118}\nEopf; \u{1d53c}\n\
    Epsilon; \u{395}\nEqual; \u{2a75}\nEqualTilde; \u{2242}\nEquilibrium; \u{21cc}\nEscr; \u{2130}\n\
    Esim; \u{2a73}\nEta; \u{397}\nEuml \u{cb}\nEuml; \u{cb}\nExists; \u{2203}\n\
    ExponentialE; \u{2147}\nFcy; \u{424}\nFfr; \u{1d509}\nFilledSmallSquare; \u{25fc}\n\
    FilledVerySmallSquare; \u{25aa}\nFopf; \u{1d53d}\nForAll; \u{2200}\nFouriertrf; \u{2131}\n\
    Fscr; \u{2131}\nGJcy; \u{403}\nGT >\nGT; >\nGamma; \u{393}\nGammad; \u{3dc}\nGbreve; \u{11e}\n\
    Gcedil; \u{122}\nGcirc; \u{11c}\nGcy; \u{413}\nGdot; \u{120}\nGfr; \u{1d50a}\nGg; \u{22d9}\n\
    Gopf; \u{1d53e}\nGreaterEqual; \u{2265}\nGreaterEqualLess; \u{22db}\n\
    GreaterFullEqual; \u{2267}\nGreaterGreater; \u{2aa2}\nGreaterLess; \u{2277}\n\
    GreaterSlantEqual; \u{2a7e}\nGreaterTilde; \u{2273}\nGscr; \u{1d4a2}\nGt; \u{226b}\n\
    HARDcy; \u{42a}\nHacek; \u{2c7}\nHat; ^\nHcirc; \u{124}\nHfr; \u{210c}\nHilbertSpace; \u{210b}\n\
    Hopf; \u{210d}\nHorizontalLine; \u{2500}\nHscr; \u{210b}\nHstrok; \u{126}\n\
    HumpDownHump; \u{224e}\nHumpEqual; \u{224f}\nIEcy; \u{415}\nIJlig; \u{132}\nIOcy; \u{401}\n\
    Iacute \u{cd}\nIacute; \u{cd}\nIcirc \u{ce}\nIcirc; \u{ce}\nIcy; \u{418}\nIdot; \u{130}\n\
    Ifr; \u{2111}\nIgrave \u{cc}\nIgrave; \u{cc}\nIm; \u{2111}\nImacr; \u{12a}\n\
    ImaginaryI; \u{2148}\nImplies; \u{21d2}\nInt; \u{222c}\nIntegral; \u{222b}\n\
    Intersection; \u{22c2}\nInvisibleComma; \u{2063}\nInvisibleTimes; \u{2062}\nIogon; \u{12e}\n\
    Iopf; \u{1d540}\nIota; \u{399}\nIscr; \u{2110}\nItilde; \u{128}\nIukcy; \u{406}\nIuml \u{cf}\n\
    Iuml; \u{cf}\nJcirc; \u{134}\nJcy; \u{419}\nJfr; \u{1d50d}\nJopf; \u{1d541}\nJscr; \u{1d4a5}\n\
    Jsercy; \u{408}\nJukcy; \u{404}\nKHcy; \u{425}\nKJcy; \u{40c}\nKappa; \u{39a}\nKcedil; \u{136}\n\
    Kcy; \u{41a}\nKfr; \u{1d50e}\nKopf; \u{1d542}\nKscr; \u{1d4a6}\nLJcy; \u{409}\nLT <\nLT; <\n\
    Lacute; \u{139}\nLambda; \u{39b}\nLang; \u{27ea}\nLaplacetrf; \u{2112}\nLarr; \u{219e}\n\
    Lcaron; \u{13d}\nLcedil; \u{13b}\nLcy; \u{41b}\nLeftAngleBracket; \u{27e8}\n\
    LeftArrow; \u{2190}\nLeftArrowBar; \u{21e4}\nLeftArrowRightArrow; \u{21c6}\n\
    LeftCeiling; \u{2308}\nLeftDoubleBracket; \u{27e6}\nLeftDownTeeVector; \u{2961}\n\
    LeftDownVector; \u{21c3}\nLeftDownVectorBar; \u{2959}\nLeftFloor; \u{230a}\n\
    LeftRightArrow; \u{2194}\nLeftRightVector; \u{294e}\nLeftTee; \u{22a3}\nLeftTeeArrow; \u{21a4}\n\
    LeftTeeVector; \u{295a}\nLeftTriangle; \u{22b2}\nLeftTriangleBar; \u{29cf}\n\
    LeftTriangleEqual; \u{22b4}\nLeftUpDownVector; \u{2951}\nLeftUpTeeVector; \u{2960}\n\
    LeftUpVector; \u{21bf}\nLeftUpVectorBar; \u{2958}\nLeftVector; \u{21bc}\n\
    LeftVectorBar; \u{2952}\nLeftarrow; \u{21d0}\nLeftrightarrow; \u{21d4}\n\
    LessEqualGreater; \u{22da}\nLessFullEqual; \u{2266}\nLessGreater; \u{2276}\nLessLess; \u{2aa1}\n\
    LessSlantEqual; \u{2a7d}\nLessTilde; \u{2272}\nLfr; \u{1d50f}\nLl; \u{22d8}\n\
    Lleftarrow; \u{21da}\nLmidot; \u{13f}\nLongLeftArrow; \u{27f5}\nLongLeftRightArrow; \u{27f7}\n\
    LongRightArrow; \u{27f6}\nLongleftarrow; \u{27f8}\nLongleftrightarrow; \u{27fa}\n\
    Longrightarrow; \u{27f9}\nLopf; \u{1d543}\nLowerLeftArrow; \u{2199}\nLowerRightArrow; \u{2198}\n\
    Lscr; \u{2112}\nLsh; \u{21b0}\nLstrok; \u{141}\nLt; \u{226a}\nMap; \u{2905}\nMcy; \u{41c}\n\
    MediumSpace; \u{205f}\nMellintrf; \u{2133}\nMfr; \u{1d510}\nMinusPlus; \u{2213}\n\
    Mopf; \u{1d544}\nMscr; \u{2133}\nMu; \u{39c}\nNJcy; \u{40a}\nNacute; \u{143}\nNcaron; \u{147}\n\
    Ncedil; \u{145}\nNcy; \u{41d}\nNegativeMediumSpace; \u{200b}\nNegativeThickSpace; \u{200b}\n\
    NegativeThinSpace; \u{200b}\nNegativeVeryThinSpace; \u{200b}\nNestedGreaterGreater; \u{226b}\n\
    NestedLessLess; \u{226a}\nNfr; \u{1d511}\nNoBreak; \u{2060}\n\
    NonBreakingSpace; \u{a0}\nNopf; \u{2115}\nNot; \u{2aec}\nNotCongruent; \u{2262}\n\
    NotCupCap; \u{226d}\nNotDoubleVerticalBar; \u{2226}\nNotElement; \u{2209}\nNotEqual; \u{2260}\n\
    NotEqualTilde; \u{2242}\u{338}\nNotExists; \u{2204}\nNotGreater; \u{226f}\n\
    NotGreaterEqual; \u{2271}\nNotGreaterFullEqual; \u{2267}\u{338}\n\
    NotGreaterGreater; \u{226b}\u{338}\nNotGreaterLess; \u{2279}\n\
    NotGreaterSlantEqual; \u{2a7e}\u{338}\nNotGreaterTilde; \u{2275}\n\
    NotHumpDownHump; \u{224e}\u{338}\nNotHumpEqual; \u{224f}\u{338}\nNotLeftTriangle; \u{22ea}\n\
    NotLeftTriangleBar; \u{29cf}\u{338}\nNotLeftTriangleEqual; \u{22ec}\nNotLess; \u{226e}\n\
    NotLessEqual; \u{2270}\nNotLessGreater; \u{2278}\nNotLessLess; \u{226a}\u{338}\n\
    NotLessSlantEqual; \u{2a7d}\u{338}\nNotLessTilde; \u{2274}\n\
    NotNestedGreaterGreater; \u{2aa2}\u{338}\nNotNestedLessLess; \u{2aa1}\u{338}\n\
    NotPrecedes; \u{2280}\nNotPrecedesEqual; \u{2aaf}\u{338}\nNotPrecedesSlantEqual; \u{22e0}\n\
    NotReverseElement; \u{220c}\nNotRightTriangle; \u{22eb}\nNotRightTriangleBar; \u{29d0}\u{338}\n\
    NotRightTriangleEqual; \u{22ed}\nNotSquareSubset; \u{228f}\u{338}\n\
    NotSquareSubsetEqual; \u{22e2}\nNotSquareSuperset; \u{2290}\u{338}\n\
    NotSquareSupersetEqual; \u{22e3}\nNotSubset; \u{2282}\u{20d2}\nNotSubsetEqual; \u{2288}\n\
    NotSucceeds; \u{2281}\nNotSucceedsEqual; \u{2ab0}\u{338}\nNotSucceedsSlantEqual; \u{22e1}\n\
    NotSucceedsTilde; \u{227f}\u{338}\nNotSuperset; \u{2283}\u{20d2}\nNotSupersetEqual; \u{2289}\n\
    NotTilde; \u{2241}\nNotTildeEqual; \u{2244}\nNotTildeFullEqual; \u{2247}\n\
    NotTildeTilde; \u{2249}\nNotVerticalBar; \u{2224}\nNscr; \u{1d4a9}\nNtilde \u{d1}\n\
    Ntilde; \u{d1}\nNu; \u{39d}\nOElig; \u{152}\nOacute \u{d3}\nOacute; \u{d3}\nOcirc \u{d4}\n\
    Ocirc; \u{d4}\nOcy; \u{41e}\nOdblac; \u{150}\nOfr; \u{1d512}\nOgrave \u{d2}\nOgrave; \u{d2}\n\
    Omacr; \u{14c}\nOmega; \u{3a9}\nOmicron; \u{39f}\nOopf; \u{1d546}\n\
    OpenCurlyDoubleQuote; \u{201c}\nOpenCurlyQuote; \u{2018}\nOr; \u{2a54}\nOscr; \u{1d4aa}\n\
    Oslash \u{d8}\nOslash; \u{d8}\nOtilde \u{d5}\nOtilde; \u{d5}\nOtimes; \u{2a37}\nOuml \u{d6}\n\
    Ouml; \u{d6}\nOverBar; \u{203e}\nOverBrace; \u{23de}\nOverBracket; \u{23b4}\n\
    OverParenthesis; \u{23dc}\nPartialD; \u{2202}\nPcy; \u{41f}\nPfr; \u{1d513}\nPhi; \u{3a6}\n\
    Pi; \u{3a0}\nPlusMinus; \u{b1}\nPoincareplane; \u{210c}\nPopf; \u{2119}\nPr; \u{2abb}\n\
    Precedes; \u{227a}\nPrecedesEqual; \u{2aaf}\nPrecedesSlantEqual; \u{227c}\n\
    PrecedesTilde; \u{227e}\nPrime; \u{2033}\nProduct; \u{220f}\nProportion; \u{2237}\n\
    Proportional; \u{221d}\nPscr; \u{1d4ab}\nPsi; \u{3a8}\nQUOT \"\nQUOT; \"\nQfr; \u{1d514}\n\
    Qopf; \u{211a}\nQscr; \u{1d4ac}\nRBarr; \u{2910}\nREG \u{ae}\nREG; \u{ae}\nRacute; \u{154}\n\
    Rang; \u{27eb}\nRarr; \u{21a0}\nRarrtl; \u{2916}\nRcaron; \u{158}\nRcedil; \u{156}\n\
    Rcy; \u{420}\nRe; \u{211c}\nReverseElement; \u{220b}\nReverseEquilibrium; \u{21cb}\n\
    ReverseUpEquilibrium; \u{296f}\nRfr; \u{211c}\nRho; \u{3a1}\nRightAngleBracket; \u{27e9}\n\
    RightArrow; \u{2192}\nRightArrowBar; \u{21e5}\nRightArrowLeftArrow; \u{21c4}\n\
    RightCeiling; \u{2309}\nRightDoubleBracket; \u{27e7}\nRightDownTeeVector; \u{295d}\n\
    RightDownVector; \u{21c2}\nRightDownVectorBar; \u{2955}\nRightFloor; \u{230b}\n\
    RightTee; \u{22a2}\nRightTeeArrow; \u{21a6}\nRightTeeVector; \u{295b}\nRightTriangle; \u{22b3}\n\
    RightTriangleBar; \u{29d0}\nRightTriangleEqual; \u{22b5}\nRightUpDownVector; \u{294f}\n\
    RightUpTeeVector; \u{295c}\nRightUpVector; \u{21be}\nRightUpVectorBar; \u{2954}\n\
    RightVector; \u{21c0}\nRightVectorBar; \u{2953}\nRightarrow; \u{21d2}\nRopf; \u{211d}\n\
    RoundImplies; \u{2970}\nRrightarrow; \u{21db}\nRscr; \u{211b}\nRsh; \u{21b1}\n\
    RuleDelayed; \u{29f4}\nSHCHcy; \u{429}\nSHcy; \u{428}\nSOFTcy; \u{42c}\nSacute; \u{15a}\n\
    Sc; \u{2abc}\nScaron; \u{160}\nScedil; \u{15e}\nScirc; \u{15c}\nScy; \u{421}\nSfr; \u{1d516}\n\
    ShortDownArrow; \u{2193}\nShortLeftArrow; \u{2190}\nShortRightArrow; \u{2192}\n\
    ShortUpArrow; \u{2191}\nSigma; \u{3a3}\nSmallCircle; \u{2218}\nSopf; \u{1d54a}\nSqrt; \u{221a}\n\
    Square; \u{25a1}\nSquareIntersection; \u{2293}\nSquareSubset; \u{228f}\n\
    SquareSubsetEqual; \u{2291}\nSquareSuperset; \u{2290}\nSquareSupersetEqual; \u{2292}\n\
    SquareUnion; \u{2294}\nSscr; \u{1d4ae}\nStar; \u{22c6}\nSub; \u{22d0}\nSubset; \u{22d0}\n\
    SubsetEqual; \u{2286}\nSucceeds; \u{227b}\nSucceedsEqual; \u{2ab0}\n\
    SucceedsSlantEqual; \u{227d}\nSucceedsTilde; \u{227f}\nSuchThat; \u{220b}\nSum; \u{2211}\n\
    Sup; \u{22d1}\nSuperset; \u{2283}\nSupersetEqual; \u{2287}\nSupset; \u{22d1}\nTHORN \u{de}\n\
    THORN; \u{de}\nTRADE; \u{2122}\nTSHcy; \u{40b}\nTScy; \u{426}\nTab; \u{9}\nTau; \u{3a4}\n\
    Tcaron; \u{164}\nTcedil; \u{162}\nTcy; \u{422}\nTfr; \u{1d517}\nTherefore; \u{2234}\n\
    Theta; \u{398}\nThickSpace; \u{205f}\u{200a}\nThinSpace; \u{2009}\nTilde; \u{223c}\n\
    TildeEqual; \u{2243}\nTildeFullEqual; \u{2245}\nTildeTilde; \u{2248}\nTopf; \u{1d54b}\n\
    TripleDot; \u{20db}\nTscr; \u{1d4af}\nTstrok; \u{166}\nUacute \u{da}\nUacute; \u{da}\n\
    Uarr; \u{219f}\nUarrocir; \u{2949}\nUbrcy; \u{40e}\nUbreve; \u{16c}\nUcirc \u{db}\n\
    Ucirc; \u{db}\nUcy; \u{423}\nUdblac; \u{170}\nUfr; \u{1d518}\nUgrave \u{d9}\nUgrave; \u{d9}\n\
    Umacr; \u{16a}\nUnderBar; _\nUnderBrace; \u{23df}\nUnderBracket; \u{23b5}\n\
    UnderParenthesis; \u{23dd}\nUnion; \u{22c3}\nUnionPlus; \u{228e}\nUogon; \u{172}\n\
    Uopf; \u{1d54c}\nUpArrow; \u{2191}\nUpArrowBar; \u{2912}\nUpArrowDownArrow; \u{21c5}\n\
    UpDownArrow; \u{2195}\nUpEquilibrium; \u{296e}\nUpTee; \u{22a5}\nUpTeeArrow; \u{21a5}\n\
    Uparrow; \u{21d1}\nUpdownarrow; \u{21d5}\nUpperLeftArrow; \u{2196}\nUpperRightArrow; \u{2197}\n\
    Upsi; \u{3d2}\nUpsilon; \u{3a5}\nUring; \u{16e}\nUscr; \u{1d4b0}\nUtilde; \u{168}\nUuml \u{dc}\n\
    Uuml; \u{dc}\nVDash; \u{22ab}\nVbar; \u{2aeb}\nVcy; \u{412}\nVdash; \u{22a9}\nVdashl; \u{2ae6}\n\
    Vee; \u{22c1}\nVerbar; \u{2016}\nVert; \u{2016}\nVerticalBar; \u{2223}\nVerticalLine; |\n\
    VerticalSeparator; \u{2758}\nVerticalTilde; \u{2240}\nVeryThinSpace; \u{200a}\nVfr; \u{1d519}\n\
    Vopf; \u{1d54d}\nVscr; \u{1d4b1}\nVvdash; \u{22aa}\nWcirc; \u{174}\nWedge; \u{22c0}\n\
    Wfr; \u{1d51a}\nWopf; \u{1d54e}\nWscr; \u{1d4b2}\nXfr; \u{1d51b}\nXi; \u{39e}\nXopf; \u{1d54f}\n\
    Xscr; \u{1d4b3}\nYAcy; \u{42f}\nYIcy; \u{407}\nYUcy; \u{42e}\nYacute \u{dd}\nYacute; \u{dd}\n\
    Ycirc; \u{176}\nYcy; \u{42b}\nYfr; \u{1d51c}\nYopf; \u{1d550}\nYscr; \u{1d4b4}\nYuml; \u{178}\n\
    ZHcy; \u{416}\nZacute; \u{179}\nZcaron; \u{17d}\nZcy; \u{417}\nZdot; \u{17b}\n\
    ZeroWidthSpace; \u{200b}\nZeta; \u{396}\nZfr; \u{2128}\nZopf; \u{2124}\nZscr; \u{1d4b5}\n\
    aacute \u{e1}\naacute; \u{e1}\nabreve; \u{103}\nac; \u{223e}\nacE; \u{223e}\u{333}\n\
    acd; \u{223f}\nacirc \u{e2}\nacirc; \u{e2}\nacute \u{b4}\nacute; \u{b4}\nacy; \u{430}\n\
    aelig \u{e6}\naelig; \u{e6}\naf; \u{2061}\nafr; \u{1d51e}\nagrave \u{e0}\nagrave; \u{e0}\n\
    alefsym; \u{2135}\naleph; \u{2135}\nalpha; \u{3b1}\namacr; \u{101}\namalg; \u{2a3f}\namp &\n\
    amp; &\nand; \u{2227}\nandand; \u{2a55}\nandd; \u{2a5c}\nandslope; \u{2a58}\nandv; \u{2a5a}\n\
    ang; \u{2220}\nange; \u{29a4}\nangle; \u{2220}\nangmsd; \u{2221}\nangmsdaa; \u{29a8}\n\
    angmsdab; \u{29a9}\nangmsdac; \u{29aa}\nangmsdad; \u{29ab}\nangmsdae; \u{29ac}\n\
    angmsdaf; \u{29ad}\nangmsdag; \u{29ae}\nangmsdah; \u{29af}\nangrt; \u{221f}\nangrtvb; \u{22be}\n\
    angrtvbd; \u{299d}\nangsph; \u{2222}\nangst; \u{c5}\nangzarr; \u{237c}\naogon; \u{105}\n\
    aopf; \u{1d552}\nap; \u{2248}\napE; \u{2a70}\napacir; \u{2a6f}\nape; \u{224a}\napid; \u{224b}\n\
    apos; '\napprox; \u{2248}\napproxeq; \u{224a}\naring \u{e5}\naring; \u{e5}\nascr; \u{1d4b6}\n\
    ast; *\nasymp; \u{2248}\nasympeq; \u{224d}\natilde \u{e3}\natilde; \u{e3}\nauml \u{e4}\n\
    auml; \u{e4}\nawconint; \u{2233}\nawint; \u{2a11}\nbNot; \u{2aed}\nbackcong; \u{224c}\n\
    backepsilon; \u{3f6}\nbackprime; \u{2035}\nbacksim; \u{223d}\nbacksimeq; \u{22cd}\n\
    barvee; \u{22bd}\nbarwed; \u{2305}\nbarwedge; \u{2305}\nbbrk; \u{23b5}\nbbrktbrk; \u{23b6}\n\
    bcong; \u{224c}\nbcy; \u{431}\nbdquo; \u{201e}\nbecaus; \u{2235}\nbecause; \u{2235}\n\
    bemptyv; \u{29b0}\nbepsi; \u{3f6}\nbernou; \u{212c}\nbeta; \u{3b2}\nbeth; \u{2136}\n\
    between; \u{226c}\nbfr; \u{1d51f}\nbigcap; \u{22c2}\nbigcirc; \u{25ef}\nbigcup; \u{22c3}\n\
    bigodot; \u{2a00}\nbigoplus; \u{2a01}\nbigotimes; \u{2a02}\nbigsqcup; \u{2a06}\n\
    bigstar; \u{2605}\nbigtriangledown; \u{25bd}\nbigtriangleup; \u{25b3}\nbiguplus; \u{2a04}\n\
    bigvee; \u{22c1}\nbigwedge; \u{22c0}\nbkarow; \u{290d}\nblacklozenge; \u{29eb}\n\
    blacksquare; \u{25aa}\nblacktriangle; \u{25b4}\nblacktriangledown; \u{25be}\n\
    blacktriangleleft; \u{25c2}\nblacktriangleright; \u{25b8}\nblank; \u{2423}\nblk12; \u{2592}\n\
    blk14; \u{2591}\nblk34; \u{2593}\nblock; \u{2588}\nbne; =\u{20e5}\nbnequiv; \u{2261}\u{20e5}\n\
    bnot; \u{2310}\nbopf; \u{1d553}\nbot; \u{22a5}\nbottom; \u{22a5}\nbowtie; \u{22c8}\n\
    boxDL; \u{2557}\nboxDR; \u{2554}\nboxDl; \u{2556}\nboxDr; \u{2553}\nboxH; \u{2550}\n\
    boxHD; \u{2566}\nboxHU; \u{2569}\nboxHd; \u{2564}\nboxHu; \u{2567}\nboxUL; \u{255d}\n\
    boxUR; \u{255a}\nboxUl; \u{255c}\nboxUr; \u{2559}\nboxV; \u{2551}\nboxVH; \u{256c}\n\
    boxVL; \u{2563}\nboxVR; \u{2560}\nboxVh; \u{256b}\nboxVl; \u{2562}\nboxVr; \u{255f}\n\
    boxbox; \u{29c9}\nboxdL; \u{2555}\nboxdR; \u{2552}\nboxdl; \u{2510}\nboxdr; \u{250c}\n\
    boxh; \u{2500}\nboxhD; \u{2565}\nboxhU; \u{2568}\nboxhd; \u{252c}\nboxhu; \u{2534}\n\
    boxminus; \u{229f}\nboxplus; \u{229e}\nboxtimes; \u{22a0}\nboxuL; \u{255b}\nboxuR; \u{2558}\n\
    boxul; \u{2518}\nboxur; \u{2514}\nboxv; \u{2502}\nboxvH; \u{256a}\nboxvL; \u{2561}\n\
    boxvR; \u{255e}\nboxvh; \u{253c}\nboxvl; \u{2524}\nboxvr; \u{251c}\nbprime; \u{2035}\n\
    breve; \u{2d8}\nbrvbar \u{a6}\nbrvbar; \u{a6}\nbscr; \u{1d4b7}\nbsemi; \u{204f}\n\
    bsim; \u{223d}\nbsime; \u{22cd}\nbsol; \\\nbsolb; \u{29c5}\nbsolhsub; \u{27c8}\nbull; \u{2022}\n\
    bullet; \u{2022}\nbump; \u{224e}\nbumpE; \u{2aae}\nbumpe; \u{224f}\nbumpeq; \u{224f}\n\
    cacute; \u{107}\ncap; \u{2229}\ncapand; \u{2a44}\ncapbrcup; \u{2a49}\ncapcap; \u{2a4b}\n\
    capcup; \u{2a47}\ncapdot; \u{2a40}\ncaps; \u{2229}\u{fe00}\ncaret; \u{2041}\ncaron; \u{2c7}\n\
    ccaps; \u{2a4d}\nccaron; \u{10d}\nccedil \u{e7}\nccedil; \u{e7}\nccirc; \u{109}\n\
    ccups; \u{2a4c}\nccupssm; \u{2a50}\ncdot; \u{10b}\ncedil \u{b8}\ncedil; \u{b8}\n\
    cemptyv; \u{29b2}\ncent \u{a2}\ncent; \u{a2}\ncenterdot; \u{b7}\ncfr; \u{1d520}\nchcy; \u{447}\n\
    check; \u{2713}\ncheckmark; \u{2713}\nchi; \u{3c7}\ncir; \u{25cb}\ncirE; \u{29c3}\n\
    circ; \u{2c6}\ncirceq; \u{2257}\ncirclearrowleft; \u{21ba}\ncirclearrowright; \u{21bb}\n\
    circledR; \u{ae}\ncircledS; \u{24c8}\ncircledast; \u{229b}\ncircledcirc; \u{229a}\n\
    circleddash; \u{229d}\ncire; \u{2257}\ncirfnint; \u{2a10}\ncirmid; \u{2aef}\ncirscir; \u{29c2}\n\
    clubs; \u{2663}\nclubsuit; \u{2663}\ncolon; :\ncolone; \u{2254}\ncoloneq; \u{2254}\ncomma; ,\n\
    commat; @\ncomp; \u{2201}\ncompfn; \u{2218}\ncomplement; \u{2201}\ncomplexes; \u{2102}\n\
    cong; \u{2245}\ncongdot; \u{2a6d}\nconint; \u{222e}\ncopf; \u{1d554}\ncoprod; \u{2210}\n\
    copy \u{a9}\ncopy; \u{a9}\ncopysr; \u{2117}\ncrarr; \u{21b5}\ncross; \u{2717}\ncscr; \u{1d4b8}\n\
    csub; \u{2acf}\ncsube; \u{2ad1}\ncsup; \u{2ad0}\ncsupe; \u{2ad2}\nctdot; \u{22ef}\n\
    cudarrl; \u{2938}\ncudarrr; \u{2935}\ncuepr; \u{22de}\ncuesc; \u{22df}\ncularr; \u{21b6}\n\
    cularrp; \u{293d}\ncup; \u{222a}\ncupbrcap; \u{2a48}\ncupcap; \u{2a46}\ncupcup; \u{2a4a}\n\
    cupdot; \u{228d}\ncupor; \u{2a45}\ncups; \u{222a}\u{fe00}\ncurarr; \u{21b7}\ncurarrm; \u{293c}\n\
    curlyeqprec; \u{22de}\ncurlyeqsucc; \u{22df}\ncurlyvee; \u{22ce}\ncurlywedge; \u{22cf}\n\
    curren \u{a4}\ncurren; \u{a4}\ncurvearrowleft; \u{21b6}\ncurvearrowright; \u{21b7}\n\
    cuvee; \u{22ce}\ncuwed; \u{22cf}\ncwconint; \u{2232}\ncwint; \u{2231}\ncylcty; \u{232d}\n\
    dArr; \u{21d3}\ndHar; \u{2965}\ndagger; \u{2020}\ndaleth; \u{2138}\ndarr; \u{2193}\n\
    dash; \u{2010}\ndashv; \u{22a3}\ndbkarow; \u{290f}\ndblac; \u{2dd}\ndcaron; \u{10f}\n\
    dcy; \u{434}\ndd; \u{2146}\nddagger; \u{2021}\nddarr; \u{21ca}\nddotseq; \u{2a77}\ndeg \u{b0}\n\
    deg; \u{b0}\ndelta; \u{3b4}\ndemptyv; \u{29b1}\ndfisht; \u{297f}\ndfr; \u{1d521}\n\
    dharl; \u{21c3}\ndharr; \u{21c2}\ndiam; \u{22c4}\ndiamond; \u{22c4}\ndiamondsuit; \u{2666}\n\
    diams; \u{2666}\ndie; \u{a8}\ndigamma; \u{3dd}\ndisin; \u{22f2}\ndiv; \u{f7}\ndivide \u{f7}\n\
    divide; \u{f7}\ndivideontimes; \u{22c7}\ndivonx; \u{22c7}\ndjcy; \u{452}\ndlcorn; \u{231e}\n\
    dlcrop; \u{230d}\ndollar; $\ndopf; \u{1d555}\ndot; \u{2d9}\ndoteq; \u{2250}\n\
    doteqdot; \u{2251}\ndotminus; \u{2238}\ndotplus; \u{2214}\ndotsquare; \u{22a1}\n\
    doublebarwedge; \u{2306}\ndownarrow; \u{2193}\ndowndownarrows; \u{21ca}\n\
    downharpoonleft; \u{21c3}\ndownharpoonright; \u{21c2}\ndrbkarow; \u{2910}\ndrcorn; \u{231f}\n\
    drcrop; \u{230c}\ndscr; \u{1d4b9}\ndscy; \u{455}\ndsol; \u{29f6}\ndstrok; \u{111}\n\
    dtdot; \u{22f1}\ndtri; \u{25bf}\ndtrif; \u{25be}\nduarr; \u{21f5}\nduhar; \u{296f}\n\
    dwangle; \u{29a6}\ndzcy; \u{45f}\ndzigrarr; \u{27ff}\neDDot; \u{2a77}\neDot; \u{2251}\n\
    eacute \u{e9}\neacute; \u{e9}\neaster; \u{2a6e}\necaron; \u{11b}\necir; \u{2256}\necirc \u{ea}\n\
    ecirc; \u{ea}\necolon; \u{2255}\necy; \u{44d}\nedot; \u{117}\nee; \u{2147}\nefDot; \u{2252}\n\
    efr; \u{1d522}\neg; \u{2a9a}\negrave \u{e8}\negrave; \u{e8}\negs; \u{2a96}\negsdot; \u{2a98}\n\
    el; \u{2a99}\nelinters; \u{23e7}\nell; \u{2113}\nels; \u{2a95}\nelsdot; \u{2a97}\n\
    emacr; \u{113}\nempty; \u{2205}\nemptyset; \u{2205}\nemptyv; \u{2205}\nemsp13; \u{2004}\n\
    emsp14; \u{2005}\nemsp; \u{2003}\neng; \u{14b}\nensp; \u{2002}\neogon; \u{119}\n\
    eopf; \u{1d556}\nepar; \u{22d5}\neparsl; \u{29e3}\neplus; \u{2a71}\nepsi; \u{3b5}\n\
    epsilon; \u{3b5}\nepsiv; \u{3f5}\neqcirc; \u{2256}\neqcolon; \u{2255}\neqsim; \u{2242}\n\
    eqslantgtr; \u{2a96}\neqslantless; \u{2a95}\nequals; =\nequest; \u{225f}\nequiv; \u{2261}\n\
    equivDD; \u{2a78}\neqvparsl; \u{29e5}\nerDot; \u{2253}\nerarr; \u{2971}\nescr; \u{212f}\n\
    esdot; \u{2250}\nesim; \u{2242}\neta; \u{3b7}\neth \u{f0}\neth; \u{f0}\neuml \u{eb}\n\
    euml; \u{eb}\neuro; \u{20ac}\nexcl; !\nexist; \u{2203}\nexpectation; \u{2130}\n\
    exponentiale; \u{2147}\nfallingdotseq; \u{2252}\nfcy; \u{444}\nfemale; \u{2640}\n\
    ffilig; \u{fb03}\nfflig; \u{fb00}\nffllig; \u{fb04}\nffr; \u{1d523}\nfilig; \u{fb01}\n\
    fjlig; fj\nflat; \u{266d}\nfllig; \u{fb02}\nfltns; \u{25b1}\nfnof; \u{192}\nfopf; \u{1d557}\n\
    forall; \u{2200}\nfork; \u{22d4}\nforkv; \u{2ad9}\nfpartint; \u{2a0d}\nfrac12 \u{bd}\n\
    frac12; \u{bd}\nfrac13; \u{2153}\nfrac14 \u{bc}\nfrac14; \u{bc}\nfrac15; \u{2155}\n\
    frac16; \u{2159}\nfrac18; \u{215b}\nfrac23; \u{2154}\nfrac25; \u{2156}\nfrac34 \u{be}\n\
    frac34; \u{be}\nfrac35; \u{2157}\nfrac38; \u{215c}\nfrac45; \u{2158}\nfrac56; \u{215a}\n\
    frac58; \u{215d}\nfrac78; \u{215e}\nfrasl; \u{2044}\nfrown; \u{2322}\nfscr; \u{1d4bb}\n\
    gE; \u{2267}\ngEl; \u{2a8c}\ngacute; \u{1f5}\ngamma; \u{3b3}\ngammad; \u{3dd}\ngap; \u{2a86}\n\
    gbreve; \u{11f}\ngcirc; \u{11d}\ngcy; \u{433}\ngdot; \u{121}\nge; \u{2265}\ngel; \u{22db}\n\
    geq; \u{2265}\ngeqq; \u{2267}\ngeqslant; \u{2a7e}\nges; \u{2a7e}\ngescc; \u{2aa9}\n\
    gesdot; \u{2a80}\ngesdoto; \u{2a82}\ngesdotol; \u{2a84}\ngesl; \u{22db}\u{fe00}\n\
    gesles; \u{2a94}\ngfr; \u{1d524}\ngg; \u{226b}\nggg; \u{22d9}\ngimel; \u{2137}\ngjcy; \u{453}\n\
    gl; \u{2277}\nglE; \u{2a92}\ngla; \u{2aa5}\nglj; \u{2aa4}\ngnE; \u{2269}\ngnap; \u{2a8a}\n\
    gnapprox; \u{2a8a}\ngne; \u{2a88}\ngneq; \u{2a88}\ngneqq; \u{2269}\ngnsim; \u{22e7}\n\
    gopf; \u{1d558}\ngrave; `\ngscr; \u{210a}\ngsim; \u{2273}\ngsime; \u{2a8e}\ngsiml; \u{2a90}\n\
    gt >\ngt; >\ngtcc; \u{2aa7}\ngtcir; \u{2a7a}\ngtdot; \u{22d7}\ngtlPar; \u{2995}\n\
    gtquest; \u{2a7c}\ngtrapprox; \u{2a86}\ngtrarr; \u{2978}\ngtrdot; \u{22d7}\n\
    gtreqless; \u{22db}\ngtreqqless; \u{2a8c}\ngtrless; \u{2277}\ngtrsim; \u{2273}\n\
    gvertneqq; \u{2269}\u{fe00}\ngvnE; \u{2269}\u{fe00}\nhArr; \u{21d4}\nhairsp; \u{200a}\n\
    half; \u{bd}\nhamilt; \u{210b}\nhardcy; \u{44a}\nharr; \u{2194}\nharrcir; \u{2948}\n\
    harrw; \u{21ad}\nhbar; \u{210f}\nhcirc; \u{125}\nhearts; \u{2665}\nheartsuit; \u{2665}\n\
    hellip; \u{2026}\nhercon; \u{22b9}\nhfr; \u{1d525}\nhksearow; \u{2925}\nhkswarow; \u{2926}\n\
    hoarr; \u{21ff}\nhomtht; \u{223b}\nhookleftarrow; \u{21a9}\nhookrightarrow; \u{21aa}\n\
    hopf; \u{1d559}\nhorbar; \u{2015}\nhscr; \u{1d4bd}\nhslash; \u{210f}\nhstrok; \u{127}\n\
    hybull; \u{2043}\nhyphen; \u{2010}\niacute \u{ed}\niacute; \u{ed}\nic; \u{2063}\nicirc \u{ee}\n\
    icirc; \u{ee}\nicy; \u{438}\niecy; \u{435}\niexcl \u{a1}\niexcl; \u{a1}\niff; \u{21d4}\n\
    ifr; \u{1d526}\nigrave \u{ec}\nigrave; \u{ec}\nii; \u{2148}\niiiint; \u{2a0c}\niiint; \u{222d}\n\
    iinfin; \u{29dc}\niiota; \u{2129}\nijlig; \u{133}\nimacr; \u{12b}\nimage; \u{2111}\n\
    imagline; \u{2110}\nimagpart; \u{2111}\nimath; \u{131}\nimof; \u{22b7}\nimped; \u{1b5}\n\
    in; \u{2208}\nincare; \u{2105}\ninfin; \u{221e}\ninfintie; \u{29dd}\ninodot; \u{131}\n\
    int; \u{222b}\nintcal; \u{22ba}\nintegers; \u{2124}\nintercal; \u{22ba}\nintlarhk; \u{2a17}\n\
    intprod; \u{2a3c}\niocy; \u{451}\niogon; \u{12f}\niopf; \u{1d55a}\niota; \u{3b9}\n\
    iprod; \u{2a3c}\niquest \u{bf}\niquest; \u{bf}\niscr; \u{1d4be}\nisin; \u{2208}\n\
    isinE; \u{22f9}\nisindot; \u{22f5}\nisins; \u{22f4}\nisinsv; \u{22f3}\nisinv; \u{2208}\n\
    it; \u{2062}\nitilde; \u{129}\niukcy; \u{456}\niuml \u{ef}\niuml; \u{ef}\njcirc; \u{135}\n\
    jcy; \u{439}\njfr; \u{1d527}\njmath; \u{237}\njopf; \u{1d55b}\njscr; \u{1d4bf}\n\
    jsercy; \u{458}\njukcy; \u{454}\nkappa; \u{3ba}\nkappav; \u{3f0}\nkcedil; \u{137}\n\
    kcy; \u{43a}\nkfr; \u{1d528}\nkgreen; \u{138}\nkhcy; \u{445}\nkjcy; \u{45c}\nkopf; \u{1d55c}\n\
    kscr; \u{1d4c0}\nlAarr; \u{21da}\nlArr; \u{21d0}\nlAtail; \u{291b}\nlBarr; \u{290e}\n\
    lE; \u{2266}\nlEg; \u{2a8b}\nlHar; \u{2962}\nlacute; \u{13a}\nlaemptyv; \u{29b4}\n\
    lagran; \u{2112}\nlambda; \u{3bb}\nlang; \u{27e8}\nlangd; \u{2991}\nlangle; \u{27e8}\n\
    lap; \u{2a85}\nlaquo \u{ab}\nlaquo; \u{ab}\nlarr; \u{2190}\nlarrb; \u{21e4}\nlarrbfs; \u{291f}\n\
    larrfs; \u{291d}\nlarrhk; \u{21a9}\nlarrlp; \u{21ab}\nlarrpl; \u{2939}\nlarrsim; \u{2973}\n\
    larrtl; \u{21a2}\nlat; \u{2aab}\nlatail; \u{2919}\nlate; \u{2aad}\nlates; \u{2aad}\u{fe00}\n\
    lbarr; \u{290c}\nlbbrk; \u{2772}\nlbrace; {\nlbrack; [\nlbrke; \u{298b}\nlbrksld; \u{298f}\n\
    lbrkslu; \u{298d}\nlcaron; \u{13e}\nlcedil; \u{13c}\nlceil; \u{2308}\nlcub; {\nlcy; \u{43b}\n\
    ldca; \u{2936}\nldquo; \u{201c}\nldquor; \u{201e}\nldrdhar; \u{2967}\nldrushar; \u{294b}\n\
    ldsh; \u{21b2}\nle; \u{2264}\nleftarrow; \u{2190}\nleftarrowtail; \u{21a2}\n\
    leftharpoondown; \u{21bd}\nleftharpoonup; \u{21bc}\nleftleftarrows; \u{21c7}\n\
    leftrightarrow; \u{2194}\nleftrightarrows; \u{21c6}\nleftrightharpoons; \u{21cb}\n\
    leftrightsquigarrow; \u{21ad}\nleftthreetimes; \u{22cb}\nleg; \u{22da}\nleq; \u{2264}\n\
    leqq; \u{2266}\nleqslant; \u{2a7d}\nles; \u{2a7d}\nlescc; \u{2aa8}\nlesdot; \u{2a7f}\n\
    lesdoto; \u{2a81}\nlesdotor; \u{2a83}\nlesg; \u{22da}\u{fe00}\nlesges; \u{2a93}\n\
    lessapprox; \u{2a85}\nlessdot; \u{22d6}\nlesseqgtr; \u{22da}\nlesseqqgtr; \u{2a8b}\n\
    lessgtr; \u{2276}\nlesssim; \u{2272}\nlfisht; \u{297c}\nlfloor; \u{230a}\nlfr; \u{1d529}\n\
    lg; \u{2276}\nlgE; \u{2a91}\nlhard; \u{21bd}\nlharu; \u{21bc}\nlharul; \u{296a}\n\
    lhblk; \u{2584}\nljcy; \u{459}\nll; \u{226a}\nllarr; \u{21c7}\nllcorner; \u{231e}\n\
    llhard; \u{296b}\nlltri; \u{25fa}\nlmidot; \u{140}\nlmoust; \u{23b0}\nlmoustache; \u{23b0}\n\
    lnE; \u{2268}\nlnap; \u{2a89}\nlnapprox; \u{2a89}\nlne; \u{2a87}\nlneq; \u{2a87}\n\
    lneqq; \u{2268}\nlnsim; \u{22e6}\nloang; \u{27ec}\nloarr; \u{21fd}\nlobrk; \u{27e6}\n\
    longleftarrow; \u{27f5}\nlongleftrightarrow; \u{27f7}\nlongmapsto; \u{27fc}\n\
    longrightarrow; \u{27f6}\nlooparrowleft; \u{21ab}\nlooparrowright; \u{21ac}\nlopar; \u{2985}\n\
    lopf; \u{1d55d}\nloplus; \u{2a2d}\nlotimes; \u{2a34}\nlowast; \u{2217}\nlowbar; _\n\
    loz; \u{25ca}\nlozenge; \u{25ca}\nlozf; \u{29eb}\nlpar; (\nlparlt; \u{2993}\nlrarr; \u{21c6}\n\
    lrcorner; \u{231f}\nlrhar; \u{21cb}\nlrhard; \u{296d}\nlrm; \u{200e}\nlrtri; \u{22bf}\n\
    lsaquo; \u{2039}\nlscr; \u{1d4c1}\nlsh; \u{21b0}\nlsim; \u{2272}\nlsime; \u{2a8d}\n\
    lsimg; \u{2a8f}\nlsqb; [\nlsquo; \u{2018}\nlsquor; \u{201a}\nlstrok; \u{142}\nlt <\nlt; <\n\
    ltcc; \u{2aa6}\nltcir; \u{2a79}\nltdot; \u{22d6}\nlthree; \u{22cb}\nltimes; \u{22c9}\n\
    ltlarr; \u{2976}\nltquest; \u{2a7b}\nltrPar; \u{2996}\nltri; \u{25c3}\nltrie; \u{22b4}\n\
    ltrif; \u{25c2}\nlurdshar; \u{294a}\nluruhar; \u{2966}\nlvertneqq; \u{2268}\u{fe00}\n\
    lvnE; \u{2268}\u{fe00}\nmDDot; \u{223a}\nmacr \u{af}\nmacr; \u{af}\nmale; \u{2642}\n\
    malt; \u{2720}\nmaltese; \u{2720}\nmap; \u{21a6}\nmapsto; \u{21a6}\nmapstodown; \u{21a7}\n\
    mapstoleft; \u{21a4}\nmapstoup; \u{21a5}\nmarker; \u{25ae}\nmcomma; \u{2a29}\nmcy; \u{43c}\n\
    mdash; \u{2014}\nmeasuredangle; \u{2221}\nmfr; \u{1d52a}\nmho; \u{2127}\nmicro \u{b5}\n\
    micro; \u{b5}\nmid; \u{2223}\nmidast; *\nmidcir; \u{2af0}\nmiddot \u{b7}\nmiddot; \u{b7}\n\
    minus; \u{2212}\nminusb; \u{229f}\nminusd; \u{2238}\nminusdu; \u{2a2a}\nmlcp; \u{2adb}\n\
    mldr; \u{2026}\nmnplus; \u{2213}\nmodels; \u{22a7}\nmopf; \u{1d55e}\nmp; \u{2213}\n\
    mscr; \u{1d4c2}\nmstpos; \u{223e}\nmu; \u{3bc}\nmultimap; \u{22b8}\nmumap; \u{22b8}\n\
    nGg; \u{22d9}\u{338}\nnGt; \u{226b}\u{20d2}\nnGtv; \u{226b}\u{338}\nnLeftarrow; \u{21cd}\n\
    nLeftrightarrow; \u{21ce}\nnLl; \u{22d8}\u{338}\nnLt; \u{226a}\u{20d2}\nnLtv; \u{226a}\u{338}\n\
    nRightarrow; \u{21cf}\nnVDash; \u{22af}\nnVdash; \u{22ae}\nnabla; \u{2207}\nnacute; \u{144}\n\
    nang; \u{2220}\u{20d2}\nnap; \u{2249}\nnapE; \u{2a70}\u{338}\nnapid; \u{224b}\u{338}\n\
    napos; \u{149}\nnapprox; \u{2249}\nnatur; \u{266e}\nnatural; \u{266e}\nnaturals; \u{2115}\n\
    nbsp \u{a0}\nnbsp; \u{a0}\nnbump; \u{224e}\u{338}\nnbumpe; \u{224f}\u{338}\nncap; \u{2a43}\n\
    ncaron; \u{148}\nncedil; \u{146}\nncong; \u{2247}\nncongdot; \u{2a6d}\u{338}\nncup; \u{2a42}\n\
    ncy; \u{43d}\nndash; \u{2013}\nne; \u{2260}\nneArr; \u{21d7}\nnearhk; \u{2924}\n\
    nearr; \u{2197}\nnearrow; \u{2197}\nnedot; \u{2250}\u{338}\nnequiv; \u{2262}\nnesear; \u{2928}\n\
    nesim; \u{2242}\u{338}\nnexist; \u{2204}\nnexists; \u{2204}\nnfr; \u{1d52b}\n\
    ngE; \u{2267}\u{338}\nnge; \u{2271}\nngeq; \u{2271}\nngeqq; \u{2267}\u{338}\n\
    ngeqslant; \u{2a7e}\u{338}\nnges; \u{2a7e}\u{338}\nngsim; \u{2275}\nngt; \u{226f}\n\
    ngtr; \u{226f}\nnhArr; \u{21ce}\nnharr; \u{21ae}\nnhpar; \u{2af2}\nni; \u{220b}\nnis; \u{22fc}\n\
    nisd; \u{22fa}\nniv; \u{220b}\nnjcy; \u{45a}\nnlArr; \u{21cd}\nnlE; \u{2266}\u{338}\n\
    nlarr; \u{219a}\nnldr; \u{2025}\nnle; \u{2270}\nnleftarrow; \u{219a}\n\
    nleftrightarrow; \u{21ae}\nnleq; \u{2270}\nnleqq; \u{2266}\u{338}\nnleqslant; \u{2a7d}\u{338}\n\
    nles; \u{2a7d}\u{338}\nnless; \u{226e}\nnlsim; \u{2274}\nnlt; \u{226e}\nnltri; \u{22ea}\n\
    nltrie; \u{22ec}\nnmid; \u{2224}\nnopf; \u{1d55f}\nnot \u{ac}\nnot; \u{ac}\nnotin; \u{2209}\n\
    notinE; \u{22f9}\u{338}\nnotindot; \u{22f5}\u{338}\nnotinva; \u{2209}\nnotinvb; \u{22f7}\n\
    notinvc; \u{22f6}\nnotni; \u{220c}\nnotniva; \u{220c}\nnotnivb; \u{22fe}\nnotnivc; \u{22fd}\n\
    npar; \u{2226}\nnparallel; \u{2226}\nnparsl; \u{2afd}\u{20e5}\nnpart; \u{2202}\u{338}\n\
    npolint; \u{2a14}\nnpr; \u{2280}\nnprcue; \u{22e0}\nnpre; \u{2aaf}\u{338}\nnprec; \u{2280}\n\
    npreceq; \u{2aaf}\u{338}\nnrArr; \u{21cf}\nnrarr; \u{219b}\nnrarrc; \u{2933}\u{338}\n\
    nrarrw; \u{219d}\u{338}\nnrightarrow; \u{219b}\nnrtri; \u{22eb}\nnrtrie; \u{22ed}\n\
    nsc; \u{2281}\nnsccue; \u{22e1}\nnsce; \u{2ab0}\u{338}\nnscr; \u{1d4c3}\nnshortmid; \u{2224}\n\
    nshortparallel; \u{2226}\nnsim; \u{2241}\nnsime; \u{2244}\nnsimeq; \u{2244}\nnsmid; \u{2224}\n\
    nspar; \u{2226}\nnsqsube; \u{22e2}\nnsqsupe; \u{22e3}\nnsub; \u{2284}\nnsubE; \u{2ac5}\u{338}\n\
    nsube; \u{2288}\nnsubset; \u{2282}\u{20d2}\nnsubseteq; \u{2288}\nnsubseteqq; \u{2ac5}\u{338}\n\
    nsucc; \u{2281}\nnsucceq; \u{2ab0}\u{338}\nnsup; \u{2285}\nnsupE; \u{2ac6}\u{338}\n\
    nsupe; \u{2289}\nnsupset; \u{2283}\u{20d2}\nnsupseteq; \u{2289}\nnsupseteqq; \u{2ac6}\u{338}\n\
    ntgl; \u{2279}\nntilde \u{f1}\nntilde; \u{f1}\nntlg; \u{2278}\nntriangleleft; \u{22ea}\n\
    ntrianglelefteq; \u{22ec}\nntriangleright; \u{22eb}\nntrianglerighteq; \u{22ed}\nnu; \u{3bd}\n\
    num; #\nnumero; \u{2116}\nnumsp; \u{2007}\nnvDash; \u{22ad}\nnvHarr; \u{2904}\n\
    nvap; \u{224d}\u{20d2}\nnvdash; \u{22ac}\nnvge; \u{2265}\u{20d2}\nnvgt; >\u{20d2}\n\
    nvinfin; \u{29de}\nnvlArr; \u{2902}\nnvle; \u{2264}\u{20d2}\nnvlt; <\u{20d2}\n\
    nvltrie; \u{22b4}\u{20d2}\nnvrArr; \u{2903}\nnvrtrie; \u{22b5}\u{20d2}\n\
    nvsim; \u{223c}\u{20d2}\nnwArr; \u{21d6}\nnwarhk; \u{2923}\nnwarr; \u{2196}\nnwarrow; \u{2196}\n\
    nwnear; \u{2927}\noS; \u{24c8}\noacute \u{f3}\noacute; \u{f3}\noast; \u{229b}\nocir; \u{229a}\n\
    ocirc \u{f4}\nocirc; \u{f4}\nocy; \u{43e}\nodash; \u{229d}\nodblac; \u{151}\nodiv; \u{2a38}\n\
    odot; \u{2299}\nodsold; \u{29bc}\noelig; \u{153}\nofcir; \u{29bf}\nofr; \u{1d52c}\n\
    ogon; \u{2db}\nograve \u{f2}\nograve; \u{f2}\nogt; \u{29c1}\nohbar; \u{29b5}\nohm; \u{3a9}\n\
    oint; \u{222e}\nolarr; \u{21ba}\nolcir; \u{29be}\nolcross; \u{29bb}\noline; \u{203e}\n\
    olt; \u{29c0}\nomacr; \u{14d}\nomega; \u{3c9}\nomicron; \u{3bf}\nomid; \u{29b6}\n\
    ominus; \u{2296}\noopf; \u{1d560}\nopar; \u{29b7}\noperp; \u{29b9}\noplus; \u{2295}\n\
    or; \u{2228}\norarr; \u{21bb}\nord; \u{2a5d}\norder; \u{2134}\norderof; \u{2134}\nordf \u{aa}\n\
    ordf; \u{aa}\nordm \u{ba}\nordm; \u{ba}\norigof; \u{22b6}\noror; \u{2a56}\norslope; \u{2a57}\n\
    orv; \u{2a5b}\noscr; \u{2134}\noslash \u{f8}\noslash; \u{f8}\nosol; \u{2298}\notilde \u{f5}\n\
    otilde; \u{f5}\notimes; \u{2297}\notimesas; \u{2a36}\nouml \u{f6}\nouml; \u{f6}\n\
    ovbar; \u{233d}\npar; \u{2225}\npara \u{b6}\npara; \u{b6}\nparallel; \u{2225}\n\
    parsim; \u{2af3}\nparsl; \u{2afd}\npart; \u{2202}\npcy; \u{43f}\npercnt; %\nperiod; .\n\
    permil; \u{2030}\nperp; \u{22a5}\npertenk; \u{2031}\npfr; \u{1d52d}\nphi; \u{3c6}\n\
    phiv; \u{3d5}\nphmmat; \u{2133}\nphone; \u{260e}\npi; \u{3c0}\npitchfork; \u{22d4}\n\
    piv; \u{3d6}\nplanck; \u{210f}\nplanckh; \u{210e}\nplankv; \u{210f}\nplus; +\n\
    plusacir; \u{2a23}\nplusb; \u{229e}\npluscir; \u{2a22}\nplusdo; \u{2214}\nplusdu; \u{2a25}\n\
    pluse; \u{2a72}\nplusmn \u{b1}\nplusmn; \u{b1}\nplussim; \u{2a26}\nplustwo; \u{2a27}\n\
    pm; \u{b1}\npointint; \u{2a15}\npopf; \u{1d561}\npound \u{a3}\npound; \u{a3}\npr; \u{227a}\n\
    prE; \u{2ab3}\nprap; \u{2ab7}\nprcue; \u{227c}\npre; \u{2aaf}\nprec; \u{227a}\n\
    precapprox; \u{2ab7}\npreccurlyeq; \u{227c}\npreceq; \u{2aaf}\nprecnapprox; \u{2ab9}\n\
    precneqq; \u{2ab5}\nprecnsim; \u{22e8}\nprecsim; \u{227e}\nprime; \u{2032}\nprimes; \u{2119}\n\
    prnE; \u{2ab5}\nprnap; \u{2ab9}\nprnsim; \u{22e8}\nprod; \u{220f}\nprofalar; \u{232e}\n\
    profline; \u{2312}\nprofsurf; \u{2313}\nprop; \u{221d}\npropto; \u{221d}\nprsim; \u{227e}\n\
    prurel; \u{22b0}\npscr; \u{1d4c5}\npsi; \u{3c8}\npuncsp; \u{2008}\nqfr; \u{1d52e}\n\
    qint; \u{2a0c}\nqopf; \u{1d562}\nqprime; \u{2057}\nqscr; \u{1d4c6}\nquaternions; \u{210d}\n\
    quatint; \u{2a16}\nquest; ?\nquesteq; \u{225f}\nquot \"\nquot; \"\nrAarr; \u{21db}\n\
    rArr; \u{21d2}\nrAtail; \u{291c}\nrBarr; \u{290f}\nrHar; \u{2964}\nrace; \u{223d}\u{331}\n\
    racute; \u{155}\nradic; \u{221a}\nraemptyv; \u{29b3}\nrang; \u{27e9}\nrangd; \u{2992}\n\
    range; \u{29a5}\nrangle; \u{27e9}\nraquo \u{bb}\nraquo; \u{bb}\nrarr; \u{2192}\n\
    rarrap; \u{2975}\nrarrb; \u{21e5}\nrarrbfs; \u{2920}\nrarrc; \u{2933}\nrarrfs; \u{291e}\n\
    rarrhk; \u{21aa}\nrarrlp; \u{21ac}\nrarrpl; \u{2945}\nrarrsim; \u{2974}\nrarrtl; \u{21a3}\n\
    rarrw; \u{219d}\nratail; \u{291a}\nratio; \u{2236}\nrationals; \u{211a}\nrbarr; \u{290d}\n\
    rbbrk; \u{2773}\nrbrace; }\nrbrack; ]\nrbrke; \u{298c}\nrbrksld; \u{298e}\nrbrkslu; \u{2990}\n\
    rcaron; \u{159}\nrcedil; \u{157}\nrceil; \u{2309}\nrcub; }\nrcy; \u{440}\nrdca; \u{2937}\n\
    rdldhar; \u{2969}\nrdquo; \u{201d}\nrdquor; \u{201d}\nrdsh; \u{21b3}\nreal; \u{211c}\n\
    realine; \u{211b}\nrealpart; \u{211c}\nreals; \u{211d}\nrect; \u{25ad}\nreg \u{ae}\n\
    reg; \u{ae}\nrfisht; \u{297d}\nrfloor; \u{230b}\nrfr; \u{1d52f}\nrhard; \u{21c1}\n\
    rharu; \u{21c0}\nrharul; \u{296c}\nrho; \u{3c1}\nrhov; \u{3f1}\nrightarrow; \u{2192}\n\
    rightarrowtail; \u{21a3}\nrightharpoondown; \u{21c1}\nrightharpoonup; \u{21c0}\n\
    rightleftarrows; \u{21c4}\nrightleftharpoons; \u{21cc}\nrightrightarrows; \u{21c9}\n\
    rightsquigarrow; \u{219d}\nrightthreetimes; \u{22cc}\nring; \u{2da}\nrisingdotseq; \u{2253}\n\
    rlarr; \u{21c4}\nrlhar; \u{21cc}\nrlm; \u{200f}\nrmoust; \u{23b1}\nrmoustache; \u{23b1}\n\
    rnmid; \u{2aee}\nroang; \u{27ed}\nroarr; \u{21fe}\nrobrk; \u{27e7}\nropar; \u{2986}\n\
    ropf; \u{1d563}\nroplus; \u{2a2e}\nrotimes; \u{2a35}\nrpar; )\nrpargt; \u{2994}\n\
    rppolint; \u{2a12}\nrrarr; \u{21c9}\nrsaquo; \u{203a}\nrscr; \u{1d4c7}\nrsh; \u{21b1}\nrsqb; ]\n\
    rsquo; \u{2019}\nrsquor; \u{2019}\nrthree; \u{22cc}\nrtimes; \u{22ca}\nrtri; \u{25b9}\n\
    rtrie; \u{22b5}\nrtrif; \u{25b8}\nrtriltri; \u{29ce}\nruluhar; \u{2968}\nrx; \u{211e}\n\
    sacute; \u{15b}\nsbquo; \u{201a}\nsc; \u{227b}\nscE; \u{2ab4}\nscap; \u{2ab8}\nscaron; \u{161}\n\
    sccue; \u{227d}\nsce; \u{2ab0}\nscedil; \u{15f}\nscirc; \u{15d}\nscnE; \u{2ab6}\n\
    scnap; \u{2aba}\nscnsim; \u{22e9}\nscpolint; \u{2a13}\nscsim; \u{227f}\nscy; \u{441}\n\
    sdot; \u{22c5}\nsdotb; \u{22a1}\nsdote; \u{2a66}\nseArr; \u{21d8}\nsearhk; \u{2925}\n\
    searr; \u{2198}\nsearrow; \u{2198}\nsect \u{a7}\nsect; \u{a7}\nsemi; ;\nseswar; \u{2929}\n\
    setminus; \u{2216}\nsetmn; \u{2216}\nsext; \u{2736}\nsfr; \u{1d530}\nsfrown; \u{2322}\n\
    sharp; \u{266f}\nshchcy; \u{449}\nshcy; \u{448}\nshortmid; \u{2223}\nshortparallel; \u{2225}\n\
    shy \u{ad}\nshy; \u{ad}\nsigma; \u{3c3}\nsigmaf; \u{3c2}\nsigmav; \u{3c2}\nsim; \u{223c}\n\
    simdot; \u{2a6a}\nsime; \u{2243}\nsimeq; \u{2243}\nsimg; \u{2a9e}\nsimgE; \u{2aa0}\n\
    siml; \u{2a9d}\nsimlE; \u{2a9f}\nsimne; \u{2246}\nsimplus; \u{2a24}\nsimrarr; \u{2972}\n\
    slarr; \u{2190}\nsmallsetminus; \u{2216}\nsmashp; \u{2a33}\nsmeparsl; \u{29e4}\nsmid; \u{2223}\n\
    smile; \u{2323}\nsmt; \u{2aaa}\nsmte; \u{2aac}\nsmtes; \u{2aac}\u{fe00}\nsoftcy; \u{44c}\n\
    sol; /\nsolb; \u{29c4}\nsolbar; \u{233f}\nsopf; \u{1d564}\nspades; \u{2660}\n\
    spadesuit; \u{2660}\nspar; \u{2225}\nsqcap; \u{2293}\nsqcaps; \u{2293}\u{fe00}\n\
    sqcup; \u{2294}\nsqcups; \u{2294}\u{fe00}\nsqsub; \u{228f}\nsqsube; \u{2291}\n\
    sqsubset; \u{228f}\nsqsubseteq; \u{2291}\nsqsup; \u{2290}\nsqsupe; \u{2292}\n\
    sqsupset; \u{2290}\nsqsupseteq; \u{2292}\nsqu; \u{25a1}\nsquare; \u{25a1}\nsquarf; \u{25aa}\n\
    squf; \u{25aa}\nsrarr; \u{2192}\nsscr; \u{1d4c8}\nssetmn; \u{2216}\nssmile; \u{2323}\n\
    sstarf; \u{22c6}\nstar; \u{2606}\nstarf; \u{2605}\nstraightepsilon; \u{3f5}\n\
    straightphi; \u{3d5}\nstrns; \u{af}\nsub; \u{2282}\nsubE; \u{2ac5}\nsubdot; \u{2abd}\n\
    sube; \u{2286}\nsubedot; \u{2ac3}\nsubmult; \u{2ac1}\nsubnE; \u{2acb}\nsubne; \u{228a}\n\
    subplus; \u{2abf}\nsubrarr; \u{2979}\nsubset; \u{2282}\nsubseteq; \u{2286}\n\
    subseteqq; \u{2ac5}\nsubsetneq; \u{228a}\nsubsetneqq; \u{2acb}\nsubsim; \u{2ac7}\n\
    subsub; \u{2ad5}\nsubsup; \u{2ad3}\nsucc; \u{227b}\nsuccapprox; \u{2ab8}\n\
    succcurlyeq; \u{227d}\nsucceq; \u{2ab0}\nsuccnapprox; \u{2aba}\nsuccneqq; \u{2ab6}\n\
    succnsim; \u{22e9}\nsuccsim; \u{227f}\nsum; \u{2211}\nsung; \u{266a}\nsup1 \u{b9}\n\
    sup1; \u{b9}\nsup2 \u{b2}\nsup2; \u{b2}\nsup3 \u{b3}\nsup3; \u{b3}\nsup; \u{2283}\n\
    supE; \u{2ac6}\nsupdot; \u{2abe}\nsupdsub; \u{2ad8}\nsupe; \u{2287}\nsupedot; \u{2ac4}\n\
    suphsol; \u{27c9}\nsuphsub; \u{2ad7}\nsuplarr; \u{297b}\nsupmult; \u{2ac2}\nsupnE; \u{2acc}\n\
    supne; \u{228b}\nsupplus; \u{2ac0}\nsupset; \u{2283}\nsupseteq; \u{2287}\nsupseteqq; \u{2ac6}\n\
    supsetneq; \u{228b}\nsupsetneqq; \u{2acc}\nsupsim; \u{2ac8}\nsupsub; \u{2ad4}\n\
    supsup; \u{2ad6}\nswArr; \u{21d9}\nswarhk; \u{2926}\nswarr; \u{2199}\nswarrow; \u{2199}\n\
    swnwar; \u{292a}\nszlig \u{df}\nszlig; \u{df}\ntarget; \u{2316}\ntau; \u{3c4}\ntbrk; \u{23b4}\n\
    tcaron; \u{165}\ntcedil; \u{163}\ntcy; \u{442}\ntdot; \u{20db}\ntelrec; \u{2315}\n\
    tfr; \u{1d531}\nthere4; \u{2234}\ntherefore; \u{2234}\ntheta; \u{3b8}\nthetasym; \u{3d1}\n\
    thetav; \u{3d1}\nthickapprox; \u{2248}\nthicksim; \u{223c}\nthinsp; \u{2009}\nthkap; \u{2248}\n\
    thksim; \u{223c}\nthorn \u{fe}\nthorn; \u{fe}\ntilde; \u{2dc}\ntimes \u{d7}\ntimes; \u{d7}\n\
    timesb; \u{22a0}\ntimesbar; \u{2a31}\ntimesd; \u{2a30}\ntint; \u{222d}\ntoea; \u{2928}\n\
    top; \u{22a4}\ntopbot; \u{2336}\ntopcir; \u{2af1}\ntopf; \u{1d565}\ntopfork; \u{2ada}\n\
    tosa; \u{2929}\ntprime; \u{2034}\ntrade; \u{2122}\ntriangle; \u{25b5}\ntriangledown; \u{25bf}\n\
    triangleleft; \u{25c3}\ntrianglelefteq; \u{22b4}\ntriangleq; \u{225c}\ntriangleright; \u{25b9}\n\
    trianglerighteq; \u{22b5}\ntridot; \u{25ec}\ntrie; \u{225c}\ntriminus; \u{2a3a}\n\
    triplus; \u{2a39}\ntrisb; \u{29cd}\ntritime; \u{2a3b}\ntrpezium; \u{23e2}\ntscr; \u{1d4c9}\n\
    tscy; \u{446}\ntshcy; \u{45b}\ntstrok; \u{167}\ntwixt; \u{226c}\ntwoheadleftarrow; \u{219e}\n\
    twoheadrightarrow; \u{21a0}\nuArr; \u{21d1}\nuHar; \u{2963}\nuacute \u{fa}\nuacute; \u{fa}\n\
    uarr; \u{2191}\nubrcy; \u{45e}\nubreve; \u{16d}\nucirc \u{fb}\nucirc; \u{fb}\nucy; \u{443}\n\
    udarr; \u{21c5}\nudblac; \u{171}\nudhar; \u{296e}\nufisht; \u{297e}\nufr; \u{1d532}\n\
    ugrave \u{f9}\nugrave; \u{f9}\nuharl; \u{21bf}\nuharr; \u{21be}\nuhblk; \u{2580}\n\
    ulcorn; \u{231c}\nulcorner; \u{231c}\nulcrop; \u{230f}\nultri; \u{25f8}\numacr; \u{16b}\n\
    uml \u{a8}\numl; \u{a8}\nuogon; \u{173}\nuopf; \u{1d566}\nuparrow; \u{2191}\n\
    updownarrow; \u{2195}\nupharpoonleft; \u{21bf}\nupharpoonright; \u{21be}\nuplus; \u{228e}\n\
    upsi; \u{3c5}\nupsih; \u{3d2}\nupsilon; \u{3c5}\nupuparrows; \u{21c8}\nurcorn; \u{231d}\n\
    urcorner; \u{231d}\nurcrop; \u{230e}\nuring; \u{16f}\nurtri; \u{25f9}\nuscr; \u{1d4ca}\n\
    utdot; \u{22f0}\nutilde; \u{169}\nutri; \u{25b5}\nutrif; \u{25b4}\nuuarr; \u{21c8}\n\
    uuml \u{fc}\nuuml; \u{fc}\nuwangle; \u{29a7}\nvArr; \u{21d5}\nvBar; \u{2ae8}\nvBarv; \u{2ae9}\n\
    vDash; \u{22a8}\nvangrt; \u{299c}\nvarepsilon; \u{3f5}\nvarkappa; \u{3f0}\n\
    varnothing; \u{2205}\nvarphi; \u{3d5}\nvarpi; \u{3d6}\nvarpropto; \u{221d}\nvarr; \u{2195}\n\
    varrho; \u{3f1}\nvarsigma; \u{3c2}\nvarsubsetneq; \u{228a}\u{fe00}\n\
    varsubsetneqq; \u{2acb}\u{fe00}\nvarsupsetneq; \u{228b}\u{fe00}\n\
    varsupsetneqq; \u{2acc}\u{fe00}\nvartheta; \u{3d1}\nvartriangleleft; \u{22b2}\n\
    vartriangleright; \u{22b3}\nvcy; \u{432}\nvdash; \u{22a2}\nvee; \u{2228}\nveebar; \u{22bb}\n\
    veeeq; \u{225a}\nvellip; \u{22ee}\nverbar; |\nvert; |\nvfr; \u{1d533}\nvltri; \u{22b2}\n\
    vnsub; \u{2282}\u{20d2}\nvnsup; \u{2283}\u{20d2}\nvopf; \u{1d567}\nvprop; \u{221d}\n\
    vrtri; \u{22b3}\nvscr; \u{1d4cb}\nvsubnE; \u{2acb}\u{fe00}\nvsubne; \u{228a}\u{fe00}\n\
    vsupnE; \u{2acc}\u{fe00}\nvsupne; \u{228b}\u{fe00}\nvzigzag; \u{299a}\nwcirc; \u{175}\n\
    wedbar; \u{2a5f}\nwedge; \u{2227}\nwedgeq; \u{2259}\nweierp; \u{2118}\nwfr; \u{1d534}\n\
    wopf; \u{1d568}\nwp; \u{2118}\nwr; \u{2240}\nwreath; \u{2240}\nwscr; \u{1d4cc}\nxcap; \u{22c2}\n\
    xcirc; \u{25ef}\nxcup; \u{22c3}\nxdtri; \u{25bd}\nxfr; \u{1d535}\nxhArr; \u{27fa}\n\
    xharr; \u{27f7}\nxi; \u{3be}\nxlArr; \u{27f8}\nxlarr; \u{27f5}\nxmap; \u{27fc}\nxnis; \u{22fb}\n\
    xodot; \u{2a00}\nxopf; \u{1d569}\nxoplus; \u{2a01}\nxotime; \u{2a02}\nxrArr; \u{27f9}\n\
    xrarr; \u{27f6}\nxscr; \u{1d4cd}\nxsqcup; \u{2a06}\nxuplus; \u{2a04}\nxutri; \u{25b3}\n\
    xvee; \u{22c1}\nxwedge; \u{22c0}\nyacute \u{fd}\nyacute; \u{fd}\nyacy; \u{44f}\nycirc; \u{177}\n\
    ycy; \u{44b}\nyen \u{a5}\nyen; \u{a5}\nyfr; \u{1d536}\nyicy; \u{457}\nyopf; \u{1d56a}\n\
    yscr; \u{1d4ce}\nyucy; \u{44e}\nyuml \u{ff}\nyuml; \u{ff}\nzacute; \u{17a}\nzcaron; \u{17e}\n\
    zcy; \u{437}\nzdot; \u{17c}\nzeetrf; \u{2128}\nzeta; \u{3b6}\nzfr; \u{1d537}\nzhcy; \u{436}\n\
    zigrarr; \u{21dd}\nzopf; \u{1d56b}\nzscr; \u{1d4cf}\nzwj; \u{200d}\nzwnj; \u{200c}\n\
";

pub fn find(name: &str) -> Option<&'static str> {
    if name == "NewLine;" {
        return Some("\n");
    }
    let (mut low, mut high) = (0, NAMES.len());
    while low < high {
        let middle = usize::midpoint(low, high);
        let start = NAMES.as_bytes()[low..middle]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(low, |at| low + at + 1);
        let line = NAMES.get(start..)?.lines().next()?;
        let (known, text) = line.split_once(' ')?;
        match known.cmp(name) {
            core::cmp::Ordering::Equal => return Some(text),
            core::cmp::Ordering::Less => low = start + line.len() + 1,
            core::cmp::Ordering::Greater => high = start,
        }
    }
    None
}
