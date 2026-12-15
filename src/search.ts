/**
 * 中文表情包检索打分模块（纯 TypeScript，零依赖，无网络/文件系统访问）。
 *
 * score(query, text) 约定：
 * - query 为空白（空串或仅空白字符）时返回 1；
 * - 无匹配时返回 0；
 * - 正数越大表示匹配越优，精确匹配优先于口语/同义词，再优先于双字模糊匹配；
 * - 支持文件名（自动去除图片/视频扩展名）、分隔标签、多词查询排序；
 * - 对常见功能字、单字歧义词（如“马/牛/猫/狗/火/水”等）做防误匹配处理。
 */

interface SceneGroup {
  readonly name: string;
  readonly terms: readonly string[];
}

interface TextContext {
  readonly normalized: string;
  readonly compact: string;
  readonly tokens: readonly string[];
}

const SCORE = {
  EXACT_FULL: 1200,
  EXACT_TAG: 1050,
  PREFIX_TAG: 920,
  SUBSTRING: 840,
  SYNONYM_TAG: 780,
  SYNONYM_SUB: 680,
  SINGLE_GROUP_TAG: 600,
  SINGLE_GROUP_SUB: 520,
  BIGRAM_BASE: 300,
  MULTI_ALL_PER_TERM: 400,
  MULTI_ORDER_PER_TERM: 150,
  MULTI_UNORDERED_PER_TERM: 30,
  MULTI_PHRASE: 600,
} as const;

const IMAGE_OR_MEDIA_EXT_RE =
  /\.(?:png|jpe?g|gif|webp|bmp|svg|ico|avif|tiff?|mp4|webm|mov|m4v|mp3|wav)$/i;

const SEPARATOR_RE =
  /[\s_\-.,，。、;；:：!！?？|\/\\~`'"“”‘’()（）\[\]【】{}<>《》#@$%^&*+=~·…—]+/u;

/** 高频虚词与泛化单字：单独作为检索词时不触发子串/模糊匹配，避免满屏误命中。 */
const STOPWORDS: ReadonlySet<string> = new Set([
  "的",
  "了",
  "吗",
  "呢",
  "吧",
  "啊",
  "呀",
  "嘛",
  "是",
  "在",
  "有",
  "和",
  "或",
  "及",
  "着",
  "我",
  "你",
  "他",
  "她",
  "它",
  "这",
  "那",
  "一",
  "二",
  "三",
  "个",
  "不",
  "好",
  "人",
  "大",
  "小",
  "多",
  "少",
  "上",
  "下",
  "中",
  "前",
  "后",
  "里",
  "外",
  "内",
  "么",
  "之",
  "于",
  "与",
  "而",
  "且",
  "也",
  "都",
  "就",
  "又",
  "还",
  "要",
  "会",
  "能",
  "没",
  "无",
  "别",
  "很",
  "太",
  "最",
  "更",
  "被",
  "把",
  "给",
  "让",
  "对",
  "从",
  "到",
  "为",
  "以",
  "其",
  "此",
  "该",
  "各",
  "每",
  "某",
  "谁",
  "哪",
  "怎",
  "天",
  "日",
  "月",
  "年",
  "水",
  "火",
  "车",
  "门",
  "口",
  "手",
  "头",
  "心",
  "机",
  "可以",
  "没有",
  "什么",
  "怎么",
  "为什么",
  "这个",
  "那个",
  "哪个",
  "哪里",
  "这里",
  "那里",
  "现在",
  "已经",
  "还是",
  "就是",
  "只是",
  "因为",
  "所以",
  "如果",
  "虽然",
  "但是",
  "然后",
  "而且",
  "并且",
  "我们",
  "你们",
  "他们",
  "她们",
  "它们",
  "自己",
  "知道",
]);

/** 双字/多字模糊匹配中的泛化二元组，需更高重合度才采纳。 */
const GENERIC_BIGRAMS: ReadonlySet<string> = new Set([
  "今天",
  "明天",
  "昨天",
  "现在",
  "一个",
  "一些",
  "我们",
  "你们",
  "他们",
  "自己",
  "什么",
  "怎么",
  "没有",
  "不是",
  "就是",
  "知道",
  "可以",
  "因为",
  "所以",
  "真的",
  "还是",
  "已经",
]);

/** 允许作为语义别名参与匹配的明确单字（仅匹配库内多字词，不做任意单字子串匹配）。 */
const SINGLE_CHAR_ALIASES: ReadonlySet<string> = new Set([
  "笑",
  "哭",
  "怒",
  "饿",
  "馋",
  "困",
  "累",
  "穷",
  "富",
  "帅",
  "美",
  "胖",
  "瘦",
  "赞",
  "牛",
  "猫",
  "狗",
  "兔",
  "鸭",
  "鸡",
  "鸽",
  "马",
  "羊",
  "猪",
  "熊",
  "鼠",
  "虎",
  "猴",
  "蛇",
  "鹿",
  "狐",
  "狼",
  "早",
  "晚",
  "抱",
  "爱",
  "懵",
  "慌",
  "怂",
  "热",
  "冷",
  "雪",
  "雨",
  "风",
  "花",
  "6",
]);

/** 常见谐音/错别字双字模糊对照（双向索引）。 */
const FUZZY_BIGRAM_PAIRS: readonly (readonly [string, string])[] = [
  ["笑死", "笑屎"],
  ["笑死", "笑斯"],
  ["无语", "无雨"],
  ["猫咪", "喵咪"],
  ["猫咪", "猫眯"],
  ["难受", "蓝瘦"],
  ["想哭", "香菇"],
  ["真的", "尊嘟"],
  ["真的", "真嘟"],
  ["假的", "假嘟"],
  ["哈哈", "蛤蛤"],
  ["谢谢", "栓q"],
  ["厉害", "牛批"],
  ["厉害", "牛掰"],
  ["绷不住", "蚌埠住"],
  ["可爱", "可耐"],
  ["喜欢", "稀饭"],
  ["帅哥", "帅锅"],
  ["同学", "童鞋"],
];

const SCENE_GROUPS: readonly SceneGroup[] = [
  {
    name: "大笑笑死",
    terms: [
      "笑",
      "笑死",
      "笑死我了",
      "笑死个人",
      "笑不活了",
      "笑出猪叫",
      "笑到头掉",
      "笑yue了",
      "笑发财了",
      "笑吐了",
      "笑趴了",
      "捧腹大笑",
      "狂笑",
      "爆笑",
      "哈哈",
      "哈哈哈",
      "哈哈哈哈",
      "hhh",
      "hhhh",
      "233",
      "2333",
      "xswl",
      "笑屎",
      "笑屎了",
      "lol",
      "lmao",
      "绷不住了",
      "蚌埠住了",
      "绷不住",
      "难绷",
      "笑死哈哈",
      "笑拉了",
    ],
  },
  {
    name: "搞笑沙雕",
    terms: [
      "搞笑",
      "沙雕",
      "滑稽",
      "逗比",
      "逗乐",
      "整活",
      "整活儿",
      "好活",
      "绝活",
      "抽象",
      "抽象艺术",
      "乐子",
      "乐子人",
      "搞笑视频",
      "沙雕日常",
      "搞笑图片",
      "幽默",
      "冷笑话",
      "gaoxiao",
      "shadiao",
    ],
  },
  {
    name: "开心高兴",
    terms: [
      "开心",
      "高兴",
      "快乐",
      "愉快",
      "喜悦",
      "美滋滋",
      "乐呵呵",
      "笑眯眯",
      "嘻嘻",
      "嘿嘿",
      "开心到飞起",
      "快乐源泉",
      "元气满满",
      "好心情",
      "开心心",
      "快落",
      "happy",
      "今日份快乐",
      "开森",
      "开森森",
      "美滋滋的一天",
    ],
  },
  {
    name: "偷笑坏笑",
    terms: [
      "偷笑",
      "坏笑",
      "奸笑",
      "阴笑",
      "贼笑",
      "邪笑",
      "暗中观察",
      "嘿嘿嘿",
      "桀桀桀",
      "诡异一笑",
      "意味深长",
      "坏笑中",
    ],
  },
  {
    name: "哭泣伤心",
    terms: [
      "哭",
      "哭了",
      "哭哭",
      "呜呜",
      "呜呜呜",
      "嘤嘤",
      "嘤嘤嘤",
      "大哭",
      "痛哭",
      "流泪",
      "落泪",
      "泪目",
      "破防",
      "破防了",
      "破大防",
      "emo",
      "emo了",
      "伤心",
      "难过",
      "悲伤",
      "伤感",
      "心碎",
      "心碎了",
      "扎心",
      "泪崩",
      "哭晕",
      "哭死",
      "555",
      "5555",
      "qwq",
      "蓝瘦",
      "香菇",
      "想哭",
      "难受",
      "哭了哭了",
      "呜呜呜哭了",
    ],
  },
  {
    name: "委屈可怜",
    terms: [
      "委屈",
      "委屈巴巴",
      "委屈哭",
      "受委屈",
      "可怜",
      "可怜巴巴",
      "弱小可怜又无助",
      "无辜",
      "宝宝委屈",
      "宝宝心里苦",
      "心疼",
      "心疼自己",
      "可怜兮兮",
    ],
  },
  {
    name: "无语尴尬",
    terms: [
      "6",
      "无语",
      "无语了",
      "无语住",
      "无语住了",
      "无语子",
      "汗颜",
      "流汗",
      "流汗黄豆",
      "尴尬",
      "尴尬了",
      "尴尬住",
      "社死",
      "社死现场",
      "脚趾扣地",
      "抠出三室一厅",
      "无话可说",
      "一言难尽",
      "沉默",
      "沉默震耳欲聋",
      "无雨",
      "无雨子",
      "呃呃",
      "呃",
      "额",
      "emmm",
      "emm",
      "呃呃呃",
      "六",
      "wuyu",
      "shiyu",
    ],
  },
  {
    name: "生气愤怒",
    terms: [
      "怒",
      "生气",
      "气死",
      "气死了",
      "气炸",
      "气炸了",
      "愤怒",
      "发火",
      "火大",
      "恼火",
      "暴怒",
      "怒了",
      "狂怒",
      "炸毛",
      "拳头硬了",
      "忍不了",
      "忍无可忍",
      "血压升高",
      "红温",
      "红温了",
      "哼",
      "哼哼",
      "不理你了",
      "气呼呼",
      "shengqi",
    ],
  },
  {
    name: "震惊惊讶",
    terms: [
      "震惊",
      "惊呆了",
      "惊呆",
      "吓呆",
      "目瞪口呆",
      "瞠目结舌",
      "大吃一惊",
      "卧槽",
      "我靠",
      "我去",
      "天呐",
      "天哪",
      "我的天",
      "离谱",
      "离谱了",
      "就离谱",
      "不敢相信",
      "瞳孔地震",
      "细思极恐",
      "震惊脸",
      "我超",
      "好家伙",
      "好家伙我直接好家伙",
      "zhenjing",
    ],
  },
  {
    name: "疑惑问号",
    terms: [
      "懵",
      "疑惑",
      "疑问",
      "问号",
      "满脸问号",
      "满头问号",
      "黑人问号",
      "啥",
      "啥情况",
      "怎么回事",
      "不明所以",
      "摸不着头脑",
      "懵了",
      "懵逼",
      "一脸懵",
      "大脑宕机",
      "cpu烧了",
      "问号脸",
      "哈？",
      "啊？",
      "啥？",
      "???",
      "？？？",
      "一脸疑惑",
      "yihuo",
    ],
  },
  {
    name: "害怕紧张",
    terms: [
      "慌",
      "怂",
      "害怕",
      "怕了",
      "恐惧",
      "惊恐",
      "慌张",
      "紧张",
      "慌了",
      "慌得一批",
      "瑟瑟发抖",
      "抱紧自己",
      "救命",
      "救我",
      "help",
      "sos",
      "吓死",
      "吓死我了",
      "认怂",
      "秒怂",
      "方了",
      "我好方",
      "害怕jpg",
      "haipa",
    ],
  },
  {
    name: "害羞不好意思",
    terms: [
      "害羞",
      "羞涩",
      "不好意思",
      "脸红",
      "红脸",
      "腼腆",
      "娇羞",
      "扭扭捏捏",
      "羞羞",
      "捂脸",
      "遮脸",
      "没脸见人",
      "害羞羞",
      "捂脸哭",
      "脸红红",
      "haixiu",
    ],
  },
  {
    name: "无奈躺平",
    terms: [
      "累",
      "无奈",
      "无奈了",
      "叹气",
      "唉",
      "哎",
      "心累",
      "累了",
      "无力",
      "生无可恋",
      "躺平",
      "摆烂",
      "摆烂了",
      "开摆",
      "放弃",
      "无所谓",
      "随你便",
      "爱咋咋地",
      "毁灭吧",
      "赶紧的",
      "躺平了",
      "佛系",
      "随缘",
      "看破红尘",
      "累瘫",
      "身心俱疲",
      "无奈叹气",
    ],
  },
  {
    name: "爱心动",
    terms: [
      "爱",
      "爱你",
      "爱心",
      "比心",
      "么么哒",
      "亲亲",
      "kiss",
      "love",
      "喜欢你",
      "最喜欢你",
      "心动",
      "小鹿乱撞",
      "甜蜜蜜",
      "贴贴",
      "蹭蹭",
      "秀恩爱",
      "撒狗粮",
      "狗粮",
      "比心比心",
      "爱你呦",
      "爱你哟",
      "爱死你了",
      "老婆",
      "老公",
      "宝",
      "宝宝",
      "爱你哟么么哒",
    ],
  },
  {
    name: "抱抱安慰",
    terms: [
      "抱",
      "抱抱",
      "拥抱",
      "安慰",
      "摸摸",
      "摸头",
      "摸头杀",
      "拍拍",
      "不哭",
      "别哭",
      "乖",
      "听话",
      "哄你",
      "揉揉",
      "抱一抱",
      "抱紧",
      "搓搓",
      "顺毛",
      "摸摸头",
      "抱抱你",
    ],
  },
  {
    name: "撒娇卖萌可爱",
    terms: [
      "撒娇",
      "卖萌",
      "可爱",
      "超可爱",
      "萌",
      "萌萌哒",
      "卡哇伊",
      "cute",
      "奶凶",
      "奶萌",
      "嘤嘤怪",
      "夹子音",
      "胖宝宝",
      "软糯",
      "q弹",
      "awsl",
      "啊我死了",
      "太可爱了",
      "可爱捏",
      "可爱滴",
      "萌化了",
      "keai",
    ],
  },
  {
    name: "早安起床",
    terms: [
      "早",
      "早安",
      "早上好",
      "早八",
      "早八人",
      "起床",
      "起床了",
      "醒来",
      "醒了",
      "新的一天",
      "morning",
      "gm",
      "goodmorning",
      "早起",
      "早起打卡",
      "早呀",
      "早啊",
      "早上好啊",
      "zaoan",
    ],
  },
  {
    name: "晚安睡觉",
    terms: [
      "晚",
      "困",
      "晚安",
      "晚上好",
      "睡了",
      "睡觉",
      "去睡了",
      "困了",
      "好困",
      "瞌睡",
      "打瞌睡",
      "犯困",
      "入睡",
      "熬夜",
      "通宵",
      "goodnight",
      "gn",
      "zz",
      "zzz",
      "睡眠",
      "晚安安",
      "晚安啦",
      "睡觉觉",
      "困困",
      "困死了",
      "想睡觉",
      "wanan",
    ],
  },
  {
    name: "谢谢感恩",
    terms: [
      "谢谢",
      "感谢",
      "感恩",
      "多谢",
      "谢谢老板",
      "感谢大佬",
      "感恩的心",
      "跪谢",
      "磕头感谢",
      "thanks",
      "thankyou",
      "ty",
      "3q",
      "thx",
      "栓q",
      "谢了",
      "多谢款待",
      "谢谢喵",
      "感谢有你",
      "xiexie",
    ],
  },
  {
    name: "道歉对不起",
    terms: [
      "对不起",
      "抱歉",
      "道歉",
      "认错",
      "我错了",
      "sorry",
      "斯密马赛",
      "私密马赛",
      "果咩",
      "果咩那塞",
      "鞠躬道歉",
      "跪了",
      "下跪",
      "红豆泥",
      "红豆泥斯密马赛",
      "错错",
      "赔罪",
      "duibuqi",
    ],
  },
  {
    name: "好的收到",
    terms: [
      "好的",
      "收到",
      "ok",
      "okay",
      "没问题",
      "可以",
      "好嘞",
      "好哒",
      "遵命",
      "明白",
      "了解",
      "赞同",
      "同意",
      "yes",
      "yep",
      "yeah",
      "嗯嗯",
      "收到老板",
      "马上办",
      "好滴",
      "好呀",
      "行的",
      "okok",
      "o了",
      "安排",
      "安排上了",
      "haode",
    ],
  },
  {
    name: "拒绝不行",
    terms: [
      "不行",
      "不要",
      "拒绝",
      "不可以",
      "no",
      "nope",
      "达咩",
      "打咩",
      "大漏特漏",
      "想都别想",
      "没门",
      "不可能",
      "拒绝三连",
      "不要啊",
      "别别别",
      "哒咩",
      "不阔以",
      "buxing",
    ],
  },
  {
    name: "在吗等待",
    terms: [
      "在吗",
      "在不在",
      "在忙",
      "稍等",
      "等等",
      "等一下",
      "马上来",
      "来了",
      "来啦",
      "wait",
      "loading",
      "加载中",
      "转圈圈",
      "在的",
      "来了来了",
      "等下",
      "等一等",
      "马上到",
      "催更",
      "在吗在吗",
    ],
  },
  {
    name: "点赞厉害",
    terms: [
      "赞",
      "牛",
      "点赞",
      "厉害",
      "牛逼",
      "666",
      "6666",
      "六六六",
      "yyds",
      "永远的神",
      "永远滴神",
      "绝绝子",
      "强",
      "太强了",
      "大佬",
      "大神",
      "respect",
      "瑞思拜",
      "膜拜",
      "佩服",
      "鼓掌",
      "拍手",
      "撒花",
      "庆祝",
      "喝彩",
      "牛哇",
      "牛批",
      "牛掰",
      "优秀",
      "秀",
      "天秀",
      "好评",
      "双击666",
      "lihai",
    ],
  },
  {
    name: "吃瓜围观",
    terms: [
      "吃瓜",
      "吃瓜群众",
      "围观",
      "前排",
      "前排围观",
      "搬小板凳",
      "嗑瓜子",
      "看戏",
      "凑热闹",
      "打酱油",
      "路过",
      "看看",
      "瓜田",
      "大瓜",
      "有瓜",
      "搬凳子",
      "前排兜售瓜子",
      "chigua",
    ],
  },
  {
    name: "打工人上班",
    terms: [
      "打工人",
      "打工",
      "上班",
      "上班族",
      "社畜",
      "搬砖",
      "干活",
      "工作",
      "职场",
      "老板",
      "甲方",
      "乙方",
      "改需求",
      "需求",
      "加班",
      "996",
      "007",
      "福报",
      "对齐颗粒度",
      "抓手",
      "赋能",
      "闭环",
      "复盘",
      "拉通",
      "底层逻辑",
      "组合拳",
      "方法论",
      "颗粒度",
      "上班打卡",
      "上班人",
      "卑微打工人",
      "dagr",
      "shangban",
    ],
  },
  {
    name: "摸鱼内卷",
    terms: [
      "摸鱼",
      "划水",
      "偷懒",
      "带薪拉屎",
      "带薪摸鱼",
      "浑水摸鱼",
      "悄悄摸鱼",
      "内卷",
      "卷王",
      "反内卷",
      "摸鱼中",
      "划水中",
      "带薪上厕所",
      "厕所摸鱼",
      "不想上班",
      "上班摸鱼",
      "moyu",
      "neijuan",
    ],
  },
  {
    name: "干饭美食",
    terms: [
      "饿",
      "馋",
      "干饭",
      "干饭人",
      "吃饭",
      "吃了吗",
      "开饭",
      "饿了",
      "好饿",
      "饥肠辘辘",
      "馋了",
      "流口水",
      "美食",
      "外卖",
      "夜宵",
      "宵夜",
      "火锅",
      "烧烤",
      "奶茶",
      "咖啡",
      "嗦粉",
      "干饭魂",
      "干饭啦",
      "干饭时间",
      "恰饭",
      "恰饭了",
      "吃饭饭",
      "好饿好饿",
      "饿了么",
      "疯狂星期四",
      "v我50",
      "v50",
      "ganfan",
    ],
  },
  {
    name: "穷没钱",
    terms: [
      "穷",
      "没钱",
      "穷死了",
      "吃土",
      "吃土了",
      "月光族",
      "月底",
      "余额不足",
      "钱包空了",
      "花呗",
      "账单",
      "贫穷",
      "贫穷限制了想象",
      "负婆",
      "负翁",
      "白嫖",
      "砍价",
      "薅羊毛",
      "穷鬼",
      "贫困户",
      "钱包空空",
      "两袖清风",
      "一毛不拔",
      "省钱",
      "meiqian",
    ],
  },
  {
    name: "有钱发财",
    terms: [
      "富",
      "有钱",
      "暴富",
      "一夜暴富",
      "发财",
      "恭喜发财",
      "红包",
      "收钱",
      "转账",
      "土豪",
      "炫富",
      "凡尔赛",
      "凡尔赛文学",
      "低调",
      "朴实无华",
      "有钱任性",
      "财大气粗",
      "壕",
      "壕无人性",
      "发红包",
      "抢红包",
      "手气最佳",
      "facai",
    ],
  },
  {
    name: "周末放假",
    terms: [
      "周末",
      "放假",
      "假期",
      "双休",
      "周五",
      "星期五",
      "周一",
      "星期一",
      "假期综合症",
      "调休",
      "补班",
      "法定节假日",
      "周末愉快",
      "周末快乐",
      "放假啦",
      "放假了",
      "终于周五",
      "黑色星期一",
      "星期零",
      "节后综合症",
      "zhoumo",
      "fangjia",
    ],
  },
  {
    name: "猫咪",
    terms: [
      "猫",
      "猫咪",
      "猫猫",
      "小猫",
      "喵喵",
      "喵星人",
      "铲屎官",
      "撸猫",
      "吸猫",
      "橘猫",
      "狸花猫",
      "布偶猫",
      "英短",
      "美短",
      "哈基米",
      "小猫咪",
      "猫主子",
      "猫奴",
      "喵喵喵",
      "喵呜",
      "猫meme",
      "猫咪日常",
      "cat",
      "cats",
      "kitty",
      "kitten",
      "meow",
      "maomi",
    ],
  },
  {
    name: "狗狗",
    terms: [
      "狗",
      "狗狗",
      "小狗",
      "狗子",
      "汪汪",
      "汪星人",
      "修狗",
      "舔狗",
      "单身狗",
      "金毛",
      "哈士奇",
      "二哈",
      "柴犬",
      "柯基",
      "泰迪",
      "小狗狗",
      "狗勾",
      "汪呜",
      "汪汪汪",
      "线条小狗",
      "狗meme",
      "dog",
      "dogs",
      "puppy",
      "woof",
      "gougou",
    ],
  },
  {
    name: "其他动物",
    terms: [
      "兔",
      "鸭",
      "鸡",
      "鸽",
      "马",
      "羊",
      "猪",
      "熊",
      "鼠",
      "虎",
      "猴",
      "蛇",
      "鹿",
      "狐",
      "狼",
      "熊猫",
      "国宝",
      "大熊猫",
      "小熊猫",
      "兔子",
      "兔兔",
      "鸭子",
      "可达鸭",
      "小黄鸭",
      "小鸡",
      "咕咕",
      "鸽子",
      "咕咕咕",
      "鸽了",
      "放鸽子",
      "鸽子精",
      "乌龟",
      "龟龟",
      "蜗牛",
      "树懒",
      "水豚",
      "卡皮巴拉",
      "loopy",
      "露比",
      "chiikawa",
      "乌萨奇",
      "吉伊",
      "小八",
      "吗喽",
      "猴子",
      "鼠鼠",
      "鼠鼠我呀",
      "仓鼠",
      "熊猫头",
      "小马",
      "小羊",
      "小猪",
      "小熊",
      "老虎",
      "小鹿",
      "狐狸",
      "小狼",
      "dongwu",
    ],
  },
  {
    name: "学习考试",
    terms: [
      "学习",
      "考试",
      "期末",
      "期末周",
      "复习",
      "预习",
      "挂科",
      "补考",
      "考研",
      "考公",
      "上岸",
      "背书",
      "刷题",
      "学霸",
      "学渣",
      "图书馆",
      "早读",
      "作业",
      "论文",
      "毕业",
      "答辩",
      "秃头",
      "头秃",
      "学不下去了",
      "不想学习",
      "逢考必过",
      "考神附体",
      "锦鲤",
      "转锦鲤",
      "kaoshi",
    ],
  },
  {
    name: "游戏开黑",
    terms: [
      "游戏",
      "开黑",
      "上分",
      "掉分",
      "排位",
      "王者",
      "吃鸡",
      "落地成盒",
      "苟住",
      "伏地魔",
      "菜鸡",
      "菜鸟",
      "带飞",
      "躺赢",
      "carry",
      "超神",
      "五杀",
      "团灭",
      "gg",
      "ggez",
      "挂机",
      "队友",
      "猪队友",
      "坑货",
      "网卡",
      "460",
      "连跪",
      "连胜",
      "mvp",
      "svp",
      "打游戏",
      "玩游戏",
      "开黑啦",
      "上号",
      "原神",
      "启动",
      "原神启动",
      "明日方舟",
      "王者荣耀",
      "英雄联盟",
      "youxi",
    ],
  },
  {
    name: "运动健身",
    terms: [
      "瘦",
      "健身",
      "运动",
      "减肥",
      "减脂",
      "塑形",
      "撸铁",
      "跑步",
      "帕梅拉",
      "刘畊宏",
      "本草纲目",
      "毽子操",
      "马甲线",
      "腹肌",
      "自律",
      "打卡",
      "健身打卡",
      "减肥打卡",
      "瘦成闪电",
      "燃烧我的卡路里",
      "jianshen",
    ],
  },
  {
    name: "天气季节",
    terms: [
      "热",
      "冷",
      "雪",
      "雨",
      "风",
      "天气",
      "下雨",
      "下雨了",
      "暴雨",
      "晴天",
      "大太阳",
      "好热",
      "热死了",
      "高温",
      "好冷",
      "冻死了",
      "降温",
      "下雪",
      "下雪了",
      "冬天",
      "夏天",
      "秋天",
      "春天",
      "回南天",
      "台风",
      "今天天气",
      "天气预报",
      "热成狗",
      "冷成狗",
      "暴晒",
      "刮风",
      "tianqi",
    ],
  },
  {
    name: "交通通勤",
    terms: [
      "通勤",
      "挤地铁",
      "地铁",
      "公交",
      "堵车",
      "迟到",
      "早高峰",
      "晚高峰",
      "共享单车",
      "骑车",
      "开车",
      "老司机",
      "翻车",
      "翻车现场",
      "车祸现场",
      "通勤人",
      "挤公交",
      "堵车了",
      "要迟到了",
      "打卡失败",
      "tongqin",
    ],
  },
  {
    name: "程序员数码",
    terms: [
      "程序员",
      "码农",
      "写代码",
      "代码",
      "bug",
      "debug",
      "修bug",
      "改bug",
      "上线",
      "发布",
      "版本",
      "服务器",
      "宕机",
      "崩溃",
      "蓝屏",
      "重启",
      "关机",
      "重启试试",
      "删库",
      "跑路",
      "删库跑路",
      "ai",
      "人工智能",
      "大模型",
      "gpt",
      "chatgpt",
      "deepseek",
      "kimi",
      "敲代码",
      "程序员日常",
      "头发没了",
      "格子衫",
      "chengxuyuan",
    ],
  },
  {
    name: "热门梗",
    terms: [
      "芭比q了",
      "芭比q",
      "完了",
      "完蛋",
      "寄了",
      "寄",
      "凉凉",
      "凉透了",
      "凉凉了",
      "尊嘟假嘟",
      "尊嘟",
      "假嘟",
      "真嘟假嘟",
      "挖呀挖",
      "挖呀挖呀挖",
      "在小小的花园",
      "科目三",
      "遥遥领先",
      "多巴胺",
      "美拉德",
      "搭子",
      "饭搭子",
      "旅游搭子",
      "显眼包",
      "特种兵",
      "特种兵旅游",
      "电子榨菜",
      "嘴替",
      "互联网嘴替",
      "云监工",
      "citywalk",
      "松弛感",
      "钝感力",
      "内耗",
      "精神内耗",
      "拒绝内耗",
      "情绪价值",
      "恋爱脑",
      "挖野菜",
      "王宝钏",
      "完了完了",
      "哈基米哈基米",
    ],
  },
  {
    name: "阴阳怪气敷衍",
    terms: [
      "高情商",
      "低情商",
      "你没事儿吧",
      "没事吧",
      "你没事吧",
      "不会吧",
      "不会吧不会吧",
      "阴阳怪气",
      "茶里茶气",
      "绿茶",
      "白莲花",
      "杠精",
      "键盘侠",
      "网络喷子",
      "急了",
      "他急了",
      "你急了",
      "乐",
      "孝",
      "典",
      "急",
      "绷",
      "赢",
      "麻",
      "蚌",
      "哦",
      "哦哦",
      "呵呵",
      "微笑",
      "死亡微笑",
      "礼貌微笑",
      "假笑",
      "职业假笑",
      "所以呢",
      "那咋了",
      "无人在意",
      "0人在意",
      "谁问你了",
    ],
  },
  {
    name: "打招呼称呼",
    terms: [
      "你好",
      "哈喽",
      "hello",
      "hi",
      "嗨",
      "大家好",
      "宝子",
      "宝子们",
      "集美",
      "集美们",
      "姐妹们",
      "兄弟们",
      "家人们",
      "老铁",
      "老铁们",
      "友友们",
      "uu们",
      "帅哥",
      "美女",
      "靓仔",
      "靓女",
      "嗨嗨",
      "你好呀",
      "你好啊",
      "大家早上好",
      "帅",
      "美",
      "nihao",
    ],
  },
  {
    name: "告别下线",
    terms: [
      "再见",
      "拜拜",
      "拜",
      "bye",
      "溜了",
      "溜了溜了",
      "撤了",
      "下线",
      "闪人",
      "告辞",
      "后会有期",
      "下次见",
      "明天见",
      "退网",
      "潜水",
      "冒泡",
      "诈尸",
      "上线",
      "886",
      "拜了个拜",
      "先走了",
      "跑路了",
      "告辞了",
      "zaijian",
    ],
  },
  {
    name: "恋爱单身",
    terms: [
      "脱单",
      "单身",
      "恋爱",
      "谈恋爱",
      "分手",
      "失恋",
      "前任",
      "现任",
      "暗恋",
      "表白",
      "求婚",
      "结婚",
      "离婚",
      "渣男",
      "渣女",
      "海王",
      "海后",
      "鱼塘",
      "养鱼",
      "情侣",
      "秀恩爱死得快",
      "柠檬精",
      "我酸了",
      "酸了",
      "柠檬",
      "吃柠檬",
      "lianai",
    ],
  },
  {
    name: "社恐社牛家庭",
    terms: [
      "社恐",
      "社牛",
      "社交牛逼症",
      "社交恐惧",
      "社恐星人",
      "妈妈",
      "爸爸",
      "父慈子孝",
      "熊孩子",
      "亲戚",
      "过年",
      "春节",
      "催婚",
      "催生",
      "压岁钱",
      "红包拿来",
      "走亲戚",
      "社恐日常",
      "社牛日常",
      "i人",
      "e人",
      "mbti",
      "内向",
      "外向",
      "shekong",
    ],
  },
  {
    name: "糊弄画饼",
    terms: [
      "糊弄",
      "糊弄学",
      "敷衍",
      "随便",
      "都行",
      "看你",
      "你定",
      "再说吧",
      "下次一定",
      "下次",
      "在做了",
      "新建文件夹",
      "画饼",
      "大饼",
      "望梅止渴",
      "精神胜利",
      "阿q",
      "赢麻了",
      "下次一定三连",
      "在改了",
      "马上就好",
      "快了快了",
      "huhu",
    ],
  },
  {
    name: "生病健康",
    terms: [
      "生病",
      "感冒",
      "发烧",
      "咳嗽",
      "头疼",
      "头痛",
      "肚子疼",
      "拉肚子",
      "难受",
      "不舒服",
      "医院",
      "看病",
      "吃药",
      "打针",
      "挂水",
      "躺平养病",
      "多喝热水",
      "保重身体",
      "早日康复",
      "身体被掏空",
      "亚健康",
      "shengbing",
    ],
  },
  {
    name: "帅气美丽",
    terms: [
      "帅",
      "美",
      "帅气",
      "好看",
      "漂亮",
      "美丽",
      "美貌",
      "颜值",
      "高颜值",
      "帅炸了",
      "美炸了",
      "绝美",
      "绝帅",
      "仙女",
      "男神",
      "女神",
      "颜值担当",
      "好看哭了",
      "漂亮姐姐",
      "haokan",
    ],
  },
  {
    name: "发疯文学口语",
    terms: [
      "我裂开了",
      "裂开",
      "裂开了",
      "心态崩了",
      "崩了",
      "谁懂啊",
      "家人们谁懂啊",
      "谁懂",
      "硬撑罢了",
      "早八哪有不疯的",
      "精神状态良好",
      "查询精神状态",
      "阴暗地爬行",
      "扭曲",
      "蠕动",
      "尖叫",
      "彻底疯狂",
      "我不行了",
      "一整个无语住",
      "真的栓q",
      "笑不活了家人们",
      "破防了家人们",
      "救命啊",
      "受不了",
      "受不了了",
      "顶不住",
      "顶不住了",
      "我人傻了",
      "人傻了",
      "看傻了",
      "听傻了",
      "fakais",
    ],
  },
];

const GROUP_TERMS: readonly (readonly string[])[] = SCENE_GROUPS.map((group) =>
  Array.from(new Set(group.terms.map(normalize).filter((t) => t.length > 0))),
);

const TERM_TO_GROUPS = new Map<string, number[]>();
for (let i = 0; i < GROUP_TERMS.length; i++) {
  for (const term of GROUP_TERMS[i]) {
    const list = TERM_TO_GROUPS.get(term);
    if (list) list.push(i);
    else TERM_TO_GROUPS.set(term, [i]);
  }
}

const FUZZY_LOOKUP = new Map<string, Set<string>>();
for (const [a, b] of FUZZY_BIGRAM_PAIRS) {
  const na = normalize(a);
  const nb = normalize(b);
  if (!FUZZY_LOOKUP.has(na)) FUZZY_LOOKUP.set(na, new Set());
  if (!FUZZY_LOOKUP.has(nb)) FUZZY_LOOKUP.set(nb, new Set());
  FUZZY_LOOKUP.get(na)!.add(nb);
  FUZZY_LOOKUP.get(nb)!.add(na);
}

function normalize(input: string): string {
  return input.normalize("NFKC").toLowerCase().replace(/\s+/g, " ").trim();
}

function splitPieces(input: string): string[] {
  const pieces: string[] = [];
  for (const raw of input.split(SEPARATOR_RE)) {
    if (!raw) continue;
    const sub = raw.match(
      /[a-z]+|\d+|\p{Script=Han}+|[^\p{Script=Han}\da-z]+/gu,
    );
    if (sub) pieces.push(...sub.filter(Boolean));
    else pieces.push(raw);
  }
  return pieces;
}

function uniqueBigrams(input: string): string[] {
  const chars = Array.from(input);
  if (chars.length < 2) return [];
  const set = new Set<string>();
  for (let i = 0; i < chars.length - 1; i++) {
    set.add(chars[i] + chars[i + 1]);
  }
  return Array.from(set);
}

function prepareText(text: string): TextContext | null {
  const trimmed = text.trim();
  if (!trimmed) return null;
  const withoutExt = IMAGE_OR_MEDIA_EXT_RE.test(trimmed)
    ? trimmed.replace(IMAGE_OR_MEDIA_EXT_RE, "")
    : trimmed;
  // 保留驼峰分词能力（如 catMeme -> cat meme）
  const expanded = withoutExt
    .replace(/([a-z\d])([A-Z])/g, "$1 $2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2");
  const normalized = normalize(expanded);
  const tokens = splitPieces(normalized);
  const compact = normalized.replace(/[^\p{L}\p{N}]+/gu, "");
  if (!compact) return null;
  return { normalized, compact, tokens };
}

function scoreSingleChar(term: string, ctx: TextContext): number {
  if (STOPWORDS.has(term)) return 0;
  if (ctx.compact === term) return SCORE.EXACT_FULL + 2;
  if (ctx.tokens.includes(term)) return SCORE.EXACT_TAG + 2;
  if (!SINGLE_CHAR_ALIASES.has(term)) return 0;

  const groups = TERM_TO_GROUPS.get(term);
  if (!groups) return 0;
  let best = 0;
  for (const gIdx of groups) {
    for (const syn of GROUP_TERMS[gIdx]) {
      if (Array.from(syn).length < 2) continue;
      if (ctx.tokens.includes(syn)) {
        best = Math.max(
          best,
          SCORE.SINGLE_GROUP_TAG + Math.min(Array.from(syn).length, 12),
        );
      } else if (ctx.compact.includes(syn)) {
        const inToken = ctx.tokens.some(
          (tok) => tok.length > syn.length && tok.includes(syn),
        );
        const density = Math.max(0, 20 - (ctx.compact.length - syn.length) * 3);
        best = Math.max(
          best,
          SCORE.SINGLE_GROUP_SUB + (inToken ? 15 : 0) + density,
        );
      }
    }
  }
  return best;
}

function scoreBigramFuzzy(term: string, ctx: TextContext): number {
  const qBigrams = uniqueBigrams(term);
  if (qBigrams.length === 0) return 0;
  const qSet = new Set(qBigrams);
  const qChars = Array.from(term);
  const isPureShortLatin = /^[a-z]{1,3}$/.test(term);
  const fuzzyEquiv = qChars.length === 2 ? FUZZY_LOOKUP.get(term) : undefined;

  const targets: readonly string[] =
    ctx.tokens.length > 0 ? [...ctx.tokens, ctx.compact] : [ctx.compact];
  let best = 0;

  for (const target of targets) {
    const isToken = ctx.tokens.includes(target);
    // 短英文词（如 ai/hi/no/cat）不做纯英文长单词内部的子串误匹配
    if (
      isPureShortLatin &&
      /^[a-z]+$/.test(target) &&
      target.length > term.length
    )
      continue;

    const tBigrams = uniqueBigrams(target);
    if (tBigrams.length > 0) {
      const shared: string[] = [];
      let allGeneric = true;
      for (const bg of tBigrams) {
        if (qSet.has(bg)) {
          shared.push(bg);
          if (!GENERIC_BIGRAMS.has(bg)) allGeneric = false;
        }
      }
      if (shared.length > 0 && !(allGeneric && shared.length < 2)) {
        const dice = (2 * shared.length) / (qBigrams.length + tBigrams.length);
        const overlap =
          shared.length / Math.min(qBigrams.length, tBigrams.length);
        if (dice >= 0.4 || (overlap >= 0.5 && dice >= 0.3)) {
          const sim = Math.max(dice, Math.min(0.85, overlap * 0.75));
          best = Math.max(
            best,
            SCORE.BIGRAM_BASE + Math.round(260 * sim) + (isToken ? 20 : 0),
          );
        }
      }
    }

    if (qChars.length === 2) {
      const tChars = Array.from(target);
      // 隔一字按序命中（如“笑到死”命中“笑死”），仅限短标签，避免长句噪声
      if (isToken && tChars.length >= 3 && tChars.length <= 4) {
        for (let i = 0; i + 2 < tChars.length; i++) {
          if (tChars[i] === qChars[0] && tChars[i + 2] === qChars[1]) {
            best = Math.max(best, SCORE.BIGRAM_BASE + 170);
            break;
          }
        }
      }
      // 常见谐音/错别字双字模糊
      if (fuzzyEquiv) {
        for (const bg of tBigrams) {
          if (fuzzyEquiv.has(bg)) {
            best = Math.max(best, SCORE.BIGRAM_BASE + 210 + (isToken ? 15 : 0));
            break;
          }
        }
      }
    }
  }
  return best;
}

function scoreTerm(term: string, ctx: TextContext): number {
  if (!term || STOPWORDS.has(term)) return 0;
  const termChars = Array.from(term);
  if (termChars.length === 1) return scoreSingleChar(term, ctx);

  let best = 0;
  const lenBonus = Math.min(termChars.length, 20) * 2;

  // 1. 字面精确匹配（全文/完整标签）
  if (ctx.compact === term) best = Math.max(best, SCORE.EXACT_FULL + lenBonus);
  if (ctx.tokens.includes(term))
    best = Math.max(best, SCORE.EXACT_TAG + lenBonus);

  // 2. 字面包含匹配（前缀优先于中部包含，短文本优先）
  if (ctx.compact.includes(term)) {
    const isShortLatin = /^[a-z]{1,3}$/.test(term);
    const validTokens = ctx.tokens.filter(
      (tok) =>
        !(isShortLatin && /^[a-z]+$/.test(tok) && tok.length > term.length),
    );
    const inToken = validTokens.some(
      (tok) => tok.length > term.length && tok.includes(term),
    );
    const isPrefix = validTokens.some(
      (tok) => tok.length > term.length && tok.startsWith(term),
    );
    const base = inToken
      ? isPrefix
        ? SCORE.PREFIX_TAG
        : SCORE.SUBSTRING
      : SCORE.SUBSTRING - 30;
    const density = Math.max(0, 32 - (ctx.compact.length - term.length) * 4);
    best = Math.max(best, base + density);
  }

  // 3. 中文口语 / 同义词场景库匹配（精确标签同义词 > 包含同义词）
  const groups = TERM_TO_GROUPS.get(term);
  if (groups) {
    for (const gIdx of groups) {
      for (const syn of GROUP_TERMS[gIdx]) {
        if (syn === term || Array.from(syn).length < 2) continue;
        if (ctx.tokens.includes(syn)) {
          best = Math.max(
            best,
            SCORE.SYNONYM_TAG + Math.min(Array.from(syn).length, 12),
          );
        } else if (ctx.compact.includes(syn)) {
          const inToken = ctx.tokens.some(
            (tok) => tok.length > syn.length && tok.includes(syn),
          );
          const density = Math.max(
            0,
            24 - (ctx.compact.length - syn.length) * 4,
          );
          best = Math.max(
            best,
            SCORE.SYNONYM_SUB + (inToken ? 20 : 0) + density,
          );
        }
      }
    }
  }

  // 4. 文件名/标签双字模糊匹配（Dice 重合度 + 按序隔字 + 谐音错别字）
  if (best < SCORE.SYNONYM_SUB) {
    best = Math.max(best, scoreBigramFuzzy(term, ctx));
  }

  return best;
}

function splitQueryTerms(normalizedQuery: string): string[] {
  const seen = new Set<string>();
  const terms: string[] = [];
  for (const piece of splitPieces(normalizedQuery)) {
    if (!piece || STOPWORDS.has(piece) || seen.has(piece)) continue;
    seen.add(piece);
    terms.push(piece);
  }
  return terms;
}

function checkOrder(positions: readonly number[]): boolean {
  for (let i = 0; i < positions.length; i++) {
    if (positions[i] < 0) return false;
  }
  for (let i = 1; i < positions.length; i++) {
    if (positions[i] <= positions[i - 1]) return false;
  }
  return true;
}

/**
 * 计算中文检索词 query 与表情包文本 text（文件名/标签/描述）的匹配分数。
 * - 空白 query 返回 1；无匹配返回 0；正数越大越优。
 */
function rank(query: string, text: string): number {
  if (typeof query !== "string" || typeof text !== "string") return 0;
  if (query.trim() === "") return 1;

  const normalizedQuery = normalize(query);
  if (!normalizedQuery) return 1;

  const ctx = prepareText(text);
  if (!ctx) return 0;

  const terms = splitQueryTerms(normalizedQuery);
  if (terms.length === 0) return 0;

  if (terms.length === 1) {
    return Math.round(scoreTerm(terms[0], ctx));
  }

  const termScores = terms.map((term) => scoreTerm(term, ctx));
  let sum = 0;
  let matchedCount = 0;
  for (const s of termScores) {
    if (s > 0) {
      matchedCount++;
      sum += s;
    }
  }
  if (matchedCount === 0) return 0;

  const n = terms.length;
  let total: number;

  if (matchedCount === n) {
    // 全部命中：基础分之和 + 全命中加成 + 顺序/短语加成
    total = sum + SCORE.MULTI_ALL_PER_TERM * n;

    const charPositions = terms.map((t) => ctx.compact.indexOf(t));
    if (checkOrder(charPositions)) {
      total += SCORE.MULTI_ORDER_PER_TERM * n;
    } else if (charPositions.every((p) => p >= 0)) {
      total += SCORE.MULTI_ORDER_PER_TERM * n * 0.2;
    } else {
      const tokenPositions = terms.map((t) => {
        const idx = ctx.tokens.findIndex((tok) => tok.includes(t));
        if (idx < 0) return -1;
        return idx * 100 + ctx.tokens[idx].indexOf(t);
      });
      if (checkOrder(tokenPositions)) {
        total += SCORE.MULTI_ORDER_PER_TERM * n * 0.8;
      } else if (tokenPositions.every((p) => p >= 0)) {
        total += SCORE.MULTI_ORDER_PER_TERM * n * 0.16;
      } else {
        total += SCORE.MULTI_UNORDERED_PER_TERM * n;
      }
    }

    const compactQuery = terms.join("");
    if (ctx.compact === compactQuery) {
      total += SCORE.MULTI_PHRASE + 100;
    } else if (ctx.compact.includes(compactQuery)) {
      total += SCORE.MULTI_PHRASE;
    }
  } else {
    // 部分命中：按覆盖率折算，确保全命中候选始终排在部分命中之前
    const coverage = matchedCount / n;
    total = sum * (0.45 + 0.55 * coverage) + 100 * coverage;
  }

  return Math.round(total);
}

const extra = [
  ["真的栓q", "栓q", "谢谢", "感谢"],
  ["芭比q", "完了", "完蛋", "寄了"],
  ["无语", "麻了", "服了"],
  ["不想上班", "摸鱼", "摆烂", "躺平", "划水"],
];
export function score(query: string, text: string): number {
  const n = rank(query, text);
  if (n || !query || !text) return n;
  const q = query.toLowerCase(),
    t = text.toLowerCase();
  return extra.some(
    (g) => g.some((x) => q.includes(x)) && g.some((x) => t.includes(x)),
  )
    ? 5
    : 0;
}
